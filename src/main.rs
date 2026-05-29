#[tokio::main]
async fn main() -> anyhow::Result<()> {
    bchess::run().await
}
