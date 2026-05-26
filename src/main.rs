#[tokio::main]
async fn main() -> anyhow::Result<()> {
    devopsphone::run().await
}
