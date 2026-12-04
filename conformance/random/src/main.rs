#![allow(unused_imports)]
mod generated;
use generated::{common, dispatch};

use common::{Case, Runtime, V};
use laravel_rust_format_core::php::PhpKey;
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use std::time::Instant;

fn pattern(case: &Case) -> common::Outcome {
    use laravel_rust_format_core::str::*;
    let a = |i| case.arg(i).str();
    match case.func.as_str() {
        "is_match" => is_match(&[a(0)], a(1)).map(V::Bool),
        "match_first" => match_first(a(0), a(1)).map(|hit| V::Str(hit.to_owned())),
        "match_all" => {
            match_all(a(0), a(1)).map(|hits| V::List(hits.into_iter().map(|hit| V::Str(hit.to_owned())).collect()))
        }
        "replace_matches" => replace_matches_with_limit(&[a(0)], a(1), a(2), case.arg(3).int()).map(V::Str),
        _ => return common::unknown(case),
    }
    .map_err(|e| e.to_string())
}

fn encode(v: V) -> Value {
    match v {
        V::Null => Value::Null,
        V::Bool(b) => json!(b),
        V::Int(n) => json!(n),
        V::Float(n) => {
            json!({"t":"float","v": if n.is_nan() {"NAN".into()} else if n == f64::INFINITY {"INF".into()} else if n == f64::NEG_INFINITY {"-INF".into()} else {format!("{n:?}")}, "bits":format!("{:016x}", n.to_bits())})
        }
        V::Str(s) => json!(s),
        V::List(l) => Value::Array(l.into_iter().map(encode).collect()),
        V::Map(m) => {
            json!({"t":"map","v":m.into_iter().map(|(k,v)| [match k {PhpKey::Int(n)=>json!(n),PhpKey::String(s)=>json!(s)}, encode(v)]).collect::<Vec<_>>()})
        }
        V::Date(s) => json!({"t":"date","v":s}),
        V::Error { class, message } => json!({"t":"error","class":class,"message":message}),
    }
}
fn main() -> io::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--zones") {
        for zone in jiff::tz::db().available() {
            println!("{zone}");
        }
        return Ok(());
    }
    let runtime = Runtime {
        php_major: 8,
        php_minor: std::env::var("ORACLE_PHP_MINOR").map_or(4, |minor| minor.parse().expect("PHP minor")),
        icu_major: std::env::var("ORACLE_ICU_MAJOR")
            .expect("ORACLE_ICU_MAJOR")
            .parse()
            .expect("ICU major"),
    };
    let out = io::stdout().lock();
    let mut out = io::BufWriter::new(out);
    for line in io::stdin().lock().lines() {
        let line = line?;
        let start = Instant::now();
        let reply = std::panic::catch_unwind(|| {
            let item: Value = serde_json::from_str(&line).unwrap();
            let group = item["group"].as_str().expect("group");
            let case = Case {
                id: item["id"].as_str().unwrap_or("").into(),
                func: item["fn"].as_str().expect("fn").into(),
                args: item["args"]
                    .as_array()
                    .expect("args")
                    .iter()
                    .map(V::from_json)
                    .collect(),
                now: item["now"].as_str().map(str::to_owned),
                out: V::Null,
            };
            dispatch(group, &case, runtime).map_or_else(|e| json!({"harness":"rust error","message":e}), encode)
        })
        .unwrap_or_else(|e| {
            let message = e
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| e.downcast_ref::<&str>().copied())
                .unwrap_or("unknown");
            json!({"harness":"panic","message":message})
        });
        if start.elapsed().as_secs_f64() > 1.0 {
            eprintln!("slow case {:?} {line}", start.elapsed());
        }
        writeln!(out, "{reply}")?;
        if std::env::var_os("INTERACTIVE").is_some() {
            out.flush()?;
        }
    }
    Ok(())
}
