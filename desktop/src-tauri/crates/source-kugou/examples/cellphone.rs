//! 手机号验证码登录探针。
//!
//! `cargo run -p source-kugou --example cellphone -- ..\..\probe\rust-state.json <凭据 json>`
//! 凭据文件：`{"mobile":"...","code":"..."}`。只打印成功/失败，不打印手机号与 token。

use serde_json::Value;
use source_kugou::State;

#[tokio::main]
async fn main() {
    let state_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| r"D:\HJH\YM\Audigo\probe\rust-state.json".into());
    let cred_path = std::env::args().nth(2).expect("需要凭据 json 路径");
    let cred: Value = serde_json::from_str(&std::fs::read_to_string(cred_path).expect("读凭据"))
        .expect("凭据 json");
    let mobile = cred.get("mobile").and_then(|x| x.as_str()).expect("mobile");
    let code = cred.get("code").and_then(|x| x.as_str()).expect("code");
    let userid = cred.get("userid").and_then(|x| x.as_u64());

    let state = State::load_or_create(std::path::Path::new(&state_path));
    let mut client = state.client().expect("client");
    client.debug = std::env::var("KUGOU_DEBUG").is_ok();
    if !client.has_device_id() {
        client.register_device().await.expect("register");
    }

    match client.login_cellphone(mobile, code, userid).await {
        Ok(source_kugou::CellphoneLogin::LoggedIn(auth)) => {
            println!("OK userid={}", auth.userid)
        }
        Ok(source_kugou::CellphoneLogin::NeedAccount(accounts)) => {
            println!("NEED_ACCOUNT {}", accounts.len());
            for a in accounts {
                println!(
                    "  userid={} nickname={} username={}",
                    a.userid, a.nickname, a.username
                );
            }
        }
        Err(e) => println!("FAIL {e}"),
    }
}
