//! Local HTTP service. No authentication. Any process on this machine can call it.

use std::sync::{Arc, Mutex};

use conexus::http::{router, AppState};
use conexus::{default_db_path, Conexus};

#[tokio::main]
async fn main() {
    let mut db_path = default_db_path();
    let mut bind = "127.0.0.1:8787".to_string();
    let mut project_name = "Conexus".to_string();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "serve" => {}
            "--db" => {
                if let Some(p) = args.next() {
                    db_path = p.into();
                }
            }
            "--bind" => {
                if let Some(b) = args.next() {
                    bind = b;
                }
            }
            "--name" => {
                if let Some(n) = args.next() {
                    project_name = n;
                }
            }
            "--help" | "-h" => {
                eprintln!(
                    "conexus serve [--db PATH] [--bind HOST:PORT] [--name PROJECT]\nThis HTTP server has no authentication."
                );
                return;
            }
            other => {
                eprintln!("unknown arg: {other}");
                std::process::exit(2);
            }
        }
    }

    let conexus = Conexus::open_path(&db_path).expect("open database");
    conexus.seed_lookups().expect("seed lookups");
    let state = AppState {
        db: Arc::new(Mutex::new(conexus)),
        project_name,
    };
    let app = router(state);
    let listener = tokio::net::TcpListener::bind(&bind)
        .await
        .expect("bind");
    eprintln!(
        "conexus listening on http://{bind} (no authentication). db={}",
        db_path.display()
    );
    axum::serve(listener, app).await.expect("server");
}
