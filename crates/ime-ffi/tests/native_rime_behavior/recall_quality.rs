//! REV-04. Compare the two production FFI entry points with the same synthetic seeds.
use super::*;
use radishlex_ime_userdb::SelectionEventDraft;
use std::path::Path;

use FirstPage::{AppendAfter, Unchanged};
use Seed::{Empty, Import, Learn};

enum Seed {
    Empty,
    Learn(&'static str),
    Import(Option<&'static str>),
}

enum FirstPage {
    Unchanged(usize), // one-based target rank
    AppendAfter(&'static str),
}

// The 2026-12-08 sample deliberately counts both sides of same-code competition.
const CASES: [(&str, &str, Seed, FirstPage); 14] = [
    ("shi", "时", Learn("时"), Unchanged(1)),
    ("shijian", "实践", Learn("实践"), Unchanged(1)),
    ("yiyi", "异议", Learn("异议"), Unchanged(1)),
    ("shi", "是", Learn("时"), Unchanged(2)),
    ("shijian", "时间", Learn("实践"), Unchanged(2)),
    ("beijing", "北京", Empty, Unchanged(1)),
    ("womenmingtianjian", "我们明天见", Empty, Unchanged(1)),
    ("jintiantianqihenhao", "今天天气很好", Empty, Unchanged(1)),
    ("shijian", "世间", Import(None), Unchanged(1)),
    ("shi", "时", Import(Some("shi")), Unchanged(2)),
    ("shiqiqingma", "拾柒晴码", Import(None), AppendAfter("士气")),
    ("lanlvzhou", "兰铝轴", Import(None), AppendAfter("兰")),
    ("boluonadeng", "菠萝拿灯", Import(None), AppendAfter("波")),
    ("shi", "室", Import(None), AppendAfter("市")),
];

type Page = Vec<(String, usize, u32)>;

#[test]
#[ignore = "requires pinned RADISHLEX_RIME_SHARED_DATA and isolated RADISHLEX_RIME_USER_DATA"]
fn compare_first_page_and_selection_routes() {
    let root = PathBuf::from(env::var("RADISHLEX_RIME_USER_DATA").unwrap()).join("rev04-quality");
    std::fs::create_dir(&root).expect("quality test requires a fresh directory");
    for (index, (code, target, seed, expected)) in CASES.into_iter().enumerate() {
        let path = root.join(format!("case-{index}.sqlite3"));
        let mut db = UserDb::open(&path).unwrap();
        match seed {
            Empty => {}
            Learn(text) => {
                let engine = open_session(&path, false);
                let page = type_code(&engine, code).rows;
                let position = page.iter().position(|row| row.0 == text).unwrap();
                let event = SelectionEventDraft::new("rev04", code, text, position, page.len())
                    .with_context_kind("editor");
                assert!(db.record_selection(event).unwrap().is_some());
            }
            Import(reading) => import_term(&mut db, code, target, reading),
        }
        let before = db.selection_event_count().unwrap();
        let legacy = open_session(&path, false);
        let recall = open_session(&path, true);
        let old = type_code(&legacy, code).rows;
        let new = type_code(&recall, code).rows;
        let rank = |page: &Page| page.iter().position(|row| row.0 == target).map(|i| i + 1);
        println!(
            "rank {code} {target} legacy={:?} recall={:?}",
            rank(&old),
            rank(&new)
        );
        match expected {
            Unchanged(position) => {
                assert_eq!(rank(&old), Some(position), "{code} {target}");
                assert_eq!(new, old, "{code} {target}");
            }
            AppendAfter(fifth) => {
                assert_eq!(rank(&old), None);
                assert_eq!(old.len(), 5);
                assert_eq!(old[4].0, fifth);
                assert_eq!(rank(&new), Some(6), "{code} {target}");
                assert_eq!(new.len(), 6);
                assert_eq!(
                    new[..5],
                    old,
                    "{code}: retain all five ranked engine choices"
                );
                assert_eq!(
                    new[5],
                    (
                        target.to_owned(),
                        usize::MAX,
                        RADISHLEX_CANDIDATE_SOURCE_USER_DICTIONARY
                    )
                );
                let old_pages = scan_pages(&legacy, old);
                let new_pages = scan_pages(&recall, new);
                assert!(
                    old_pages.len() > 1,
                    "{code}: expected more than one engine page"
                );
                assert_eq!(
                    old_pages[1..],
                    new_pages[1..],
                    "{code}: engine page boundaries changed"
                );
                for (enabled, pages) in [(false, old_pages), (true, new_pages)] {
                    for (goal, word) in [target, fifth].into_iter().enumerate() {
                        let probe = root.join(format!("probe-{index}-{enabled}-{goal}.sqlite3"));
                        verify_selection(&probe, enabled, code, target, word, &pages);
                    }
                }
            }
        }
        assert_eq!(db.selection_event_count().unwrap(), before);
    }
    assert_eq!(
        unsafe { radishlex_rime_runtime_shutdown(ptr::null_mut()) },
        RadishLexStatusCode::Ok
    );
}

fn import_term(db: &mut UserDb, code: &str, text: &str, reading: Option<&str>) {
    let term = DictionaryTermRecord::new(
        code,
        text,
        reading,
        TermSource::ManualImport,
        1.0,
        TermStatus::Active,
    );
    let summary = db
        .import_dictionary_records(&[term], "rev04-synthetic")
        .unwrap();
    assert_eq!(summary.inserted_terms, 1);
}

fn open_session(path: &Path, recall: bool) -> RecallTestSession {
    let shared = CString::new(env::var("RADISHLEX_RIME_SHARED_DATA").unwrap()).unwrap();
    let user = CString::new(env::var("RADISHLEX_RIME_USER_DATA").unwrap()).unwrap();
    let db = CString::new(path.to_str().unwrap()).unwrap();
    let options = RadishLexPersonalizedRimeSessionOptions {
        version: RADISHLEX_PERSONALIZED_RIME_SESSION_OPTIONS_VERSION,
        shared_data_dir: shared.as_ptr(),
        user_data_dir: user.as_ptr(),
        schema: c"radishlex_pinyin".as_ptr(),
        log_dir: ptr::null(),
        deploy_on_start: 1,
        userdb_path: db.as_ptr(),
        session_id: c"rev04-quality".as_ptr(),
    };
    let mut error = ptr::null_mut();
    let session = if recall {
        radishlex_session_new_personalized_rime_with_user_phrase_recall(&options, &mut error)
    } else {
        radishlex_session_new_personalized_rime(&options, &mut error)
    };
    assert!(!session.is_null(), "{}", unsafe { error_message(error) });
    let owner = RecallTestSession(session);
    set_context_kind(session, false, false, true, b"editor", &mut error);
    owner
}

struct Display {
    rows: Page,
    selection_id: u64,
    consumed: bool,
}

fn press(session: &RecallTestSession, key: RadishLexKeyEvent) -> Display {
    let mut result = ptr::null_mut();
    let mut error = ptr::null_mut();
    // SAFETY: the session owns the handle. Copy all borrowed candidate data before freeing the result.
    unsafe {
        assert_eq!(
            radishlex_session_handle_key_event(session.0, key, &mut result, &mut error),
            RadishLexStatusCode::Ok,
            "{}",
            error_message(error)
        );
        assert!(!result.is_null());
        assert_eq!(radishlex_key_result_commit_present(result), 0);
        let snapshot = radishlex_key_result_snapshot(result);
        assert_eq!(
            radishlex_snapshot_personalization_status(snapshot),
            RADISHLEX_PERSONALIZATION_STATUS_READY
        );
        let display = Display {
            rows: recall_test_page(snapshot, &mut error),
            selection_id: radishlex_snapshot_selection_id(snapshot),
            consumed: radishlex_key_result_consumed(result) == 1,
        };
        radishlex_key_result_free(result);
        display
    }
}

fn type_code(session: &RecallTestSession, code: &str) -> Display {
    let mut last = None;
    for key in code.chars() {
        let display = press(session, RadishLexKeyEvent::press_char(key));
        assert!(display.consumed, "{code}");
        last = Some(display);
    }
    last.unwrap()
}

fn scan_pages(session: &RecallTestSession, first: Page) -> Vec<Page> {
    let mut pages = vec![first];
    loop {
        let next = press(
            session,
            RadishLexKeyEvent::press_named(RADISHLEX_NAMED_KEY_PAGE_DOWN),
        );
        if next.rows == *pages.last().unwrap() {
            break;
        }
        assert!(next.consumed && !next.rows.is_empty());
        assert!(
            pages.len() < 256 && !pages.contains(&next.rows),
            "unexpected paging cycle or limit"
        );
        pages.push(next.rows);
    }
    // Verify the reverse route, including the first page, without using inferred engine indices.
    for expected in pages.iter().rev().skip(1) {
        let prev = press(
            session,
            RadishLexKeyEvent::press_named(RADISHLEX_NAMED_KEY_PAGE_UP),
        );
        assert!(prev.consumed);
        assert_eq!(&prev.rows, expected);
    }
    pages
}

fn verify_selection(
    path: &Path,
    recall: bool,
    code: &str,
    imported: &str,
    goal: &str,
    pages: &[Page],
) {
    let route = pages.iter().enumerate().find_map(|(turns, page)| {
        page.iter()
            .position(|row| row.0 == goal)
            .map(|i| (turns, i))
    });
    // Only 室 was selectable as a whole word on the second page before recall.
    let expected = if goal != imported {
        Some((0, 4))
    } else if recall {
        Some((0, 5))
    } else if goal == "室" {
        Some((1, 0))
    } else {
        None
    };
    assert_eq!(route, expected, "{code} {goal} recall={recall}");
    let Some((turns, index)) = route else {
        println!(
            "route {code} {goal} recall={recall} pages={} missing",
            pages.len()
        );
        return;
    };
    // Never let the first goal's learning change the next goal's ranking.
    let mut db = UserDb::open(path).unwrap();
    import_term(&mut db, code, imported, None);
    let session = open_session(path, recall);
    let mut display = type_code(&session, code);
    for expected in &pages[..turns] {
        assert_eq!(&display.rows, expected);
        display = press(
            &session,
            RadishLexKeyEvent::press_named(RADISHLEX_NAMED_KEY_PAGE_DOWN),
        );
        assert!(display.consumed);
    }
    assert_eq!(display.rows, pages[turns]);
    assert_eq!(display.selection_id != 0, recall);
    let mut result = ptr::null_mut();
    let mut error = ptr::null_mut();
    // SAFETY: use the display index and ID from the live session's last key result.
    let committed = unsafe {
        let status = if recall {
            radishlex_session_select_candidate_from_snapshot(
                session.0,
                display.selection_id,
                index,
                &mut result,
                &mut error,
            )
        } else {
            radishlex_session_select_candidate(session.0, index, &mut result, &mut error)
        };
        assert_eq!(status, RadishLexStatusCode::Ok, "{}", error_message(error));
        assert!(!result.is_null());
        assert_eq!(radishlex_key_result_consumed(result), 1);
        let committed = radishlex_key_result_commit_present(result) == 1;
        if committed {
            assert_eq!(view_to_string(radishlex_key_result_commit(result)), goal);
            assert!(result_preedit(result).is_empty());
            assert_eq!(
                radishlex_key_result_learning_disposition(result),
                RADISHLEX_LEARNING_RECORDED
            );
        } else {
            assert!(result_preedit(result).starts_with(goal));
            assert_eq!(
                radishlex_key_result_learning_disposition(result),
                RADISHLEX_LEARNING_DEFERRED
            );
        }
        radishlex_key_result_free(result);
        committed
    };
    assert_eq!(db.selection_event_count().unwrap(), i64::from(committed));
    assert_eq!(committed, goal == imported || goal == "市");
    println!("route {code} {goal} recall={recall} pages={} turns={turns} slot={} selections=1 commit={committed}", pages.len(), index + 1);
}
