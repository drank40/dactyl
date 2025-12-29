use hyper::{Request, body::Bytes};
use hyper_util::rt::TokioIo;
use serde_derive::{Deserialize, Serialize};
use tokio::net::TcpStream;
use hyper::body::Buf;
use http_body_util::BodyExt;
use trace_time::PerfTimer;

//DRY
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;


#[tokio::main]
async fn main() -> Result<()> {
    // This is where we will setup our HTTP client requests.
    env_logger::init();
    let url = "http://localhost:8080/completion".parse::<hyper::Uri>()?;

    let request = CompletionRequest {
        prompt: String::from("Hello"),
        n_predict : 1,
        n_probs : 5,
        temperature: 1.0
    };

    let t = PerfTimer::new("timer");
    let response = fetch_json(url, request).await?;
    drop(t);

    println!("response: {:#?}", response);

    Ok(())
}

async fn fetch_json(url: hyper::Uri, request : CompletionRequest) -> Result<CompletionResponse> {
    let host = url.host().expect("uri has no host");
    let port = url.port_u16().unwrap_or(80);
    let addr = format!("{}:{}", host, port);

    let stream = TcpStream::connect(addr).await?;
    let io = TokioIo::new(stream);

    let (mut sender, conn) = hyper::client::conn::http1::handshake(io).await?;
    tokio::task::spawn(async move {
        if let Err(err) = conn.await {
            println!("Connection failed: {:?}", err);
        }
    });

    let authority = url.authority().unwrap().clone();

    // Fetch the url...
    let req = Request::builder()
        .method("POST")
        .uri(url.path_and_query().unwrap().as_str())
        .header(hyper::header::HOST, authority.as_str())
        .header(hyper::header::CONTENT_TYPE, "application/json")
        .body(serde_json::to_string(&request)?)?;

    let res = sender.send_request(req).await?;

    // asynchronously aggregate the chunks of the body
    let body = res.collect().await?.aggregate();
    // try to parse as json with serde_json
    let entries = serde_json::from_reader(body.reader())?;

    Ok(entries)
}

#[derive(Serialize, Debug)]
#[allow(unused)]
struct CompletionRequest {
    pub prompt: String,
    pub n_predict : i32,
    pub n_probs : i32,
    pub temperature: f32
}

#[derive(Deserialize, Debug)]
#[allow(unused)]
struct CompletionResponse {
    completion_probabilities : Vec<BagOfEntries>
}

#[derive(Deserialize, Debug)]
#[allow(unused)]
struct Entry {
    id: i32,
    token: String,
    bytes: Vec<u8>,
    logprob: f32,
}

#[derive(Deserialize, Debug)]
#[allow(unused)]
struct BagOfEntries {
    id: i32,
    token: String,
    bytes: Vec<u8>,
    logprob: f32,
    top_logprobs : Vec<Entry>
}

