"""Check the frozen 40-3 to 40-4 pair independently of today's product version."""
import unittest

import product_metadata
import source_first as admission
import source_first_contract as contract
from source_first_io import SourceFirstError, canonical, load_json


ROOT = admission.REPO_ROOT
REVIEW = "1ac7e84d825dbecdb13f7af43a18624703003a59"
TARGET = "1773cae40371f6ebf59e930da5712a8bca1f07f0"


class SourceFirstHistoryTests(unittest.TestCase):
    def test_current_product_matches_current_version_and_layout(self):
        product_metadata.validate_source_contract()

    def test_frozen_pair_matches_reviewed_history(self):
        candidate = admission.case_candidate(ROOT, admission.FROZEN_CASE)
        _, baseline_path = admission.CASE_PATHS[admission.FROZEN_CASE]
        baseline, _ = load_json(ROOT / baseline_path, mode=0o644)
        source = candidate["frozen_handoff"]["commit"]
        admission.strict_ancestor(ROOT, source, REVIEW)
        admission.strict_ancestor(ROOT, REVIEW, TARGET)
        admission.strict_ancestor(ROOT, candidate["required_target_ancestor"], TARGET)
        for commit in (REVIEW, TARGET):
            self.assertEqual(admission.case_candidate(ROOT, admission.FROZEN_CASE, commit), candidate)
            self.assertEqual(admission.blob(ROOT, commit, baseline_path), canonical(baseline))
        admission.source_git_inputs(ROOT, baseline["source"], candidate)
        metadata = admission.committed_json(ROOT, source, admission.METADATA_PATH)
        contract.exact(admission.committed_json(ROOT, REVIEW, admission.METADATA_PATH),
                       metadata, "reviewed source metadata")
        contract.validate_metadata_pair(
            metadata, admission.committed_json(ROOT, TARGET, admission.METADATA_PATH), candidate)

    def test_later_build_cannot_qualify_for_the_frozen_pair(self):
        candidate = admission.case_candidate(ROOT, admission.FROZEN_CASE)
        later = dict(candidate["source_metadata"], build_number="41", debian_revision="1",
                     package_version="26.7.1+41-1")
        with self.assertRaisesRegex(SourceFirstError, "T metadata and adjacent revision"):
            contract.validate_candidate_metadata(later, candidate)


if __name__ == "__main__":
    unittest.main()
