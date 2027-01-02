use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use quick_base_lang::Lang;
use quick_web_base::{Error, FieldIssue, ValidationError, ValidationReason};

fn temp_lang_file(contents: &str) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "quick-web-base-lang-{}-{id}.txt",
        std::process::id()
    ));
    std::fs::write(&path, contents).expect("write temporary language file");
    path
}

#[test]
fn validation_messages_and_summary_use_web_lang_file() {
    let path = temp_lang_file(
        "error.validation_failed = 参数不合法\n\
         validation.too_short = 至少 {min} 个字符\n\
         validation.out_of_range = 需在 {min} 到 {max} 之间\n",
    );
    let lang = Lang::builder()
        .module("web", &path)
        .load()
        .expect("load temporary language file");
    quick_base_lang::init_with(lang).expect("initialize global language");

    let error = Error::validation(
        ValidationError::new()
            .min_len("password", 2, 8)
            .range("age", 200, 1, 120),
    );
    let Error::Validation(validation) = &error else {
        panic!("expected validation layer, got {}", error.layer());
    };
    assert_eq!(validation.message(), "参数不合法");
    assert_eq!(validation.issues().len(), 2);
    assert_eq!(validation.issues()[0].resolved_message(), "至少 8 个字符");
    assert_eq!(
        validation.issues()[1].resolved_message(),
        "需在 1 到 120 之间"
    );

    let overridden = FieldIssue::new("password", ValidationReason::TooShort)
        .with_arg("min", "8")
        .with_message("custom message");
    assert_eq!(overridden.resolved_message(), "custom message");

    let summary_override =
        ValidationError::from_issue(FieldIssue::new("email", ValidationReason::Missing))
            .with_message("请检查参数");
    assert_eq!(summary_override.message(), "请检查参数");

    std::fs::remove_file(&path).expect("remove temporary language file");
}
