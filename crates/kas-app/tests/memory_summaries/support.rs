//! Thin wrappers over the shared summary fixture.

use kas_app::testing::memory::SummaryFixture;
use kas_domain::Chunk;

pub(crate) type Fixture = SummaryFixture;

pub(crate) async fn fixture() -> Fixture {
    SummaryFixture::open("Summaries").await.expect("fixture")
}

pub(crate) async fn save_file(fx: &Fixture, path: &str, signature: &str) {
    fx.save_function(path, signature).await.expect("file");
}

pub(crate) fn set_hash(fx: &Fixture, path: &str, hash: &str) {
    fx.set_hash(path, hash);
}

pub(crate) async fn save_summary(fx: &Fixture, path: &str, text: &str, hash: &str) {
    fx.save_summary(path, text, hash).await.expect("summary");
}

pub(crate) async fn summary_chunk(fx: &Fixture, path: &str, hash: &str) -> Option<Chunk> {
    fx.summary_chunk(path, hash).await.expect("chunks")
}
