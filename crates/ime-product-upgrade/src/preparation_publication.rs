//! Publish only an inventory already bound to the active reservation.
//! Old v1 and released histories remain immutable at their original locations.
use super::*;

impl PreparationJournalStore {
    pub(super) fn staged_inventory_path(&self, operation: &str) -> Result<PathBuf> {
        if !inventory::valid_id(operation) {
            return Err(Error::EvidenceChanged);
        }
        Ok(self
            .store
            .root
            .path
            .join(format!(".radishlex-inventory-{operation}")))
    }

    /// A new ID cannot reuse any scratch object left by an earlier attempt.
    pub fn require_unused_preparation_id(
        &self,
        guard: &UpgradeProcessGuard,
        operation: &str,
    ) -> Result<()> {
        self.verify_guard(guard)?;
        if path_exists(&self.staged_inventory_path(operation)?)?
            || path_exists(&self.reservation_scratch(operation))?
            || path_exists(&self.store.root.path.join(HISTORY).join(operation))?
        {
            return Err(Error::EvidenceChanged);
        }
        Ok(())
    }

    /// Read-only. A pending location is legal only before the first data step.
    pub fn inspect_reserved_inventory(
        &self,
        record: &PreparationReceipt,
        hasher: &impl PreparationHasher,
    ) -> Result<bool> {
        if record.phase() != PreparationPhase::Reserved
            || self.data_root_identity() != record.binding().data_root
            || self.state_directory_identity() != record.binding().state_directory
        {
            return Err(Error::EvidenceChanged);
        }
        let operation = &record.binding().operation_id;
        if path_exists(&self.reservation_scratch(operation))? {
            return Err(Error::EvidenceChanged);
        }
        if !path_exists(&self.staged_inventory_path(operation)?)? {
            self.load_verified_previous_inventory(record, hasher)?;
            return Ok(false);
        }
        let previous = record
            .binding()
            .previous_data_operation_id
            .as_deref()
            .ok_or(Error::EvidenceChanged)?;
        if record.previous_install_evidence().is_none()
            || record.previous_release_index_identity().is_some()
            || !inventory::valid_id(previous)
        {
            return Err(Error::EvidenceChanged);
        }
        let staged = self.load_legacy_inventory(record, previous, true, hasher)?;
        self.verify_inventory_files(&staged, hasher, Some(record))?;
        Ok(true)
    }

    /// Caller holds both guards and freshly verified program authority. Repeat
    /// both parent syncs even if the directory already occupies the final slot.
    pub fn publish_reserved_inventory(
        &self,
        guard: &UpgradeProcessGuard,
        record: &PreparationReceipt,
        hasher: &impl PreparationHasher,
    ) -> Result<()> {
        let verify = || {
            if self.load_guarded(guard)?.as_ref() != Some(record)
                || self.observe_source_family(guard, hasher)? != *record.initial_source()
            {
                return Err(Error::EvidenceChanged);
            }
            self.inspect_reserved_inventory(record, hasher)
        };
        let pending = verify()?;
        let Some(previous) = record.binding().previous_data_operation_id.as_ref() else {
            return Ok(());
        };
        if record.previous_release_index_identity().is_some() {
            return Ok(());
        }
        let history = self.store.root.path.join(HISTORY);
        if pending {
            let staged = self.staged_inventory_path(&record.binding().operation_id)?;
            let inventory = self.load_legacy_inventory(record, previous, true, hasher)?;
            let parent = &inventory
                .directories
                .as_ref()
                .ok_or(Error::EvidenceChanged)?[0];
            let root = &record.binding().data_root;
            self.verify_guard(guard)?;
            radishlex_ime_exclusive_rename::rename_exclusive(
                &staged,
                (root.device_id, root.inode),
                &history.join(previous),
                (parent.device_id, parent.inode),
            )
            .map_err(|_| Error::Io)?;
        }
        self.verify_guard(guard)?;
        self.load_verified_previous_inventory(record, hasher)?;
        sync_directory(&history)?;
        sync_directory(&self.store.root.path)?;
        if verify()? {
            return Err(Error::EvidenceChanged);
        }
        Ok(())
    }
}
