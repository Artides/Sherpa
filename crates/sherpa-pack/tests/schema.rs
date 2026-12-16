//! The committed pack schema is fresh (FS-PACK-03). `SHERPA_BLESS=1` rewrites it.

use std::path::Path;

// spec: FS-PACK-03
#[test]
fn fs_pack_03_committed_schema_is_fresh() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/pack/pack.schema.json");
    let fresh =
        sherpa_base::to_canonical_file(&sherpa_pack::load::schema()).expect("it serialises");
    if std::env::var_os("SHERPA_BLESS").is_some() {
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("written");
        std::fs::write(&path, &fresh).expect("written");
        return;
    }
    assert_eq!(
        std::fs::read_to_string(&path).ok().as_deref(),
        Some(fresh.as_str()),
        "stale, regenerate with SHERPA_BLESS=1"
    );
}
