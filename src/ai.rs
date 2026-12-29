//! Разговор с сервисами ИИ: вид запроса, разбор ответа и понятные ошибки.
use serde_json::{json, Value};

/// Текст ошибки по коду ответа. Своё описание сервиса показываем, только если код незнакомый.
pub fn fail(c: u32, v: &Value) -> String {
    // подписка ChatGPT отвечает своими кодами
    match v["error"]["code"].as_str().unwrap_or("") {
        "subscription_sharing_user_not_eligible" => return "Эта подписка ChatGPT не подходит. Нужен Plus или Pro".into(),
        "subscription_sharing_usage_limit_exceeded" => return "Кончился лимит подписки ChatGPT, проверь его кнопкой «Лимиты»".into(),
        "subscription_sharing_usage_unavailable" | "subscription_sharing_user_unavailable" => return "ChatGPT сейчас не отвечает, попробуй чуть позже".into(),
        _ => {}
    }
    match c {
        401 => "Ключ не подошёл. Поставь новый в настройках".into(),
        402 => "На счёте сервиса кончились деньги".into(),
        403 => "Сервис отказал: у ключа нет доступа или он не работает в твоей стране".into(),
        404 if v["error"]["message"].as_str().is_some_and(|t| t.contains("data policy")) => "Разреши бесплатные модели на сайте OpenRouter в разделе Privacy".into(),
        404 => "Сервис убрал эту модель. Обнови остров или выбери другой ИИ".into(),
        413 => "Слишком длинный текст для этого ИИ".into(),
        429 if v["error"]["code"] == "insufficient_quota" => "На счёте сервиса кончились деньги".into(),
        429 => "Кончился лимит. Подожди минуту, а если не поможет, то до завтра".into(),
        500..=599 => "Сервис перегружен, попробуй чуть позже".into(),
        _ => format!("Ошибка {c}: {}", v["error"]["message"].as_str().unwrap_or("неизвестная").chars().take(160).collect::<String>()),
    }
}
/// Куда и что отправить. Claude сюда не входит, у него свой вид запроса.
pub fn ask(id: &str, sys: &str, msgs: &[(bool, String)]) -> (&'static str, Value) {
    let mut m: Vec<Value> = msgs.iter().map(|(me, t)| json!({"role": if *me { "user" } else { "assistant" }, "content": t})).collect();
    if id == "openai" {
        ("https://api.openai.com/v1/responses", json!({"model": "gpt-6-luna", "instructions": sys, "input": m, "max_output_tokens": 2000, "reasoning": {"effort": "none"}, "store": false}))
    } else {
        m.insert(0, json!({"role": "system", "content": sys}));
        match id {
            "groq" => ("https://api.groq.com/openai/v1/chat/completions", json!({"model": "openai/gpt-oss-120b", "messages": m, "max_completion_tokens": 2000, "reasoning_effort": "low"})),
            "deepseek" => ("https://api.deepseek.com/chat/completions", json!({"model": "deepseek-flash", "messages": m, "max_tokens": 2000, "thinking": {"type": "disabled"}})),
            _ => ("https://openrouter.ai/api/v1/chat/completions", json!({"model": "openrouter/free", "messages": m, "max_tokens": 4000})),
        }
    }
}
/// Достаёт ответ из обоих видов: chat/completions и responses.
pub fn text(c: u32, v: &Value) -> Result<String, String> {
    if c != 200 {
        return Err(fail(c, v));
    }
    // OpenRouter отдаёт ошибку модели и с кодом 200
    if v["error"].is_object() {
        return Err(fail(v["error"]["code"].as_u64().unwrap_or(500) as u32, v));
    }
    let t: String = match v["output"].as_array() {
        Some(o) => o.iter().flat_map(|x| x["content"].as_array().into_iter().flatten()).filter_map(|x| x["text"].as_str()).collect(),
        None => v["choices"][0]["message"]["content"].as_str().unwrap_or("").into(),
    };
    if t.trim().is_empty() { Err("Пустой ответ, попробуй ещё раз".into()) } else { Ok(t.trim().into()) }
}

/// Запрос за счёт подписки: только потоком и без лишних полей, иначе сервис откажет.
pub fn plan(model: &str, sys: &str, msgs: &[(bool, String)], light: bool) -> Value {
    let m: Vec<Value> = msgs.iter().map(|(me, t)| json!({"role": if *me { "user" } else { "assistant" }, "content": t})).collect();
    let mut b = json!({"model": model, "instructions": sys, "input": m, "store": false, "stream": true});
    if light {
        b["reasoning"] = json!({"effort": "low"});
    }
    b
}
/// Собирает текст из потока. Без «completed» ответ считается оборванным.
pub fn stream(s: &str) -> Result<String, String> {
    let mut t = String::new();
    for v in s.lines().filter_map(|l| serde_json::from_str::<Value>(l.strip_prefix("data:")?.trim()).ok()) {
        match v["type"].as_str().unwrap_or("") {
            "response.output_text.delta" => t += v["delta"].as_str().unwrap_or(""),
            "response.completed" => return if t.trim().is_empty() { text(200, &v["response"]) } else { Ok(t.trim().into()) },
            "response.failed" => return Err(fail(500, &v["response"])),
            "error" => return Err(fail(500, &json!({"error": {"code": v["code"], "message": v["message"]}}))),
            "response.incomplete" => break,
            _ => {}
        }
    }
    Err("Ответ оборвался, попробуй ещё раз".into())
}
/// ka…@mail.com
pub fn mask(e: &str) -> String {
    match e.split_once('@') {
        Some((a, b)) => format!("{}…@{b}", a.chars().take(2).collect::<String>()),
        None => "вход выполнен".into(),
    }
}
/// Лёгкая модель из списка подписки, иначе первая.
pub fn pick(v: &Value) -> Option<String> {
    let l: Vec<&str> = v["models"].as_array()?.iter().filter(|m| m["visibility"] == "list").filter_map(|m| m["slug"].as_str()).collect();
    l.iter().find(|m| m.contains("luna")).or(l.first()).map(|m| m.to_string())
}
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
pub fn b64(b: &[u8]) -> String {
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..=c.len() {
            s.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    s
}
pub fn unb64(s: &str) -> Option<Vec<u8>> {
    let (mut o, mut n, mut k) = (vec![], 0u32, 0);
    for c in s.trim_end_matches('=').bytes() {
        n = n << 6 | B64.iter().position(|x| *x == c)? as u32;
        k += 6;
        if k >= 8 {
            k -= 8;
            o.push((n >> k) as u8);
        }
    }
    Some(o)
}
/// Что вернул браузер: только GET на наш адрес, повторы полей не принимаем.
pub fn callback(req: &str) -> Option<Vec<(String, String)>> {
    let q = req.lines().next()?.strip_prefix("GET /auth/callback?")?.split(' ').next()?;
    let un = |s: &str| {
        let (b, mut o, mut i) = (s.as_bytes(), vec![], 0);
        while i < b.len() {
            match b[i] {
                b'%' => { o.push(u8::from_str_radix(s.get(i + 1..i + 3)?, 16).ok()?); i += 3 }
                b'+' => { o.push(b' '); i += 1 }
                c => { o.push(c); i += 1 }
            }
        }
        String::from_utf8(o).ok()
    };
    let mut v: Vec<(String, String)> = vec![];
    for p in q.split('&') {
        let (k, x) = p.split_once('=').unwrap_or((p, ""));
        let k = un(k)?;
        if v.iter().any(|y| y.0 == k) {
            return None;
        }
        v.push((k, un(x)?));
    }
    Some(v)
}
/// Разбирает удостоверение: номер ключа, подписанная часть, подпись, содержимое. Годится только RS256.
pub fn jwt(s: &str) -> Option<(String, &str, Vec<u8>, Value)> {
    let (signed, sig) = s.rsplit_once('.')?;
    let (h, b) = signed.split_once('.')?;
    let h: Value = serde_json::from_slice(&unb64(h)?).ok()?;
    if h["alg"] != "RS256" {
        return None;
    }
    Some((h["kid"].as_str()?.into(), signed, unb64(sig)?, serde_json::from_slice(&unb64(b)?).ok()?))
}
/// Нам ли выдано и не старое ли; номер и почта человека.
pub fn claims(v: &Value, iss: &str, aud: &str, nonce: &str, now: f64) -> Result<(String, String), &'static str> {
    if v["iss"] != iss {
        return Err("чужой издатель");
    }
    if v["aud"] != aud && !v["aud"].as_array().is_some_and(|a| a.len() == 1 && a[0] == aud) {
        return Err("выдано не нам");
    }
    // часы на компьютере бывают неточными
    if v["exp"].as_f64().unwrap_or(0.0) + 300.0 < now {
        return Err("просрочено");
    }
    if v["nonce"] != nonce {
        return Err("не та попытка входа");
    }
    let s = v["sub"].as_str().filter(|s| !s.is_empty()).ok_or("нет номера")?;
    Ok((s.into(), v["email"].as_str().unwrap_or("").into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn asks() {
        let h = [(true, "Привет".to_string()), (false, "Да?".to_string()), (true, "Как дела".to_string())];
        for a in crate::model::AIS.iter().filter(|a| a.id != "claude") {
            let (u, b) = ask(a.id, "Правила", &h);
            assert!(u.starts_with("https://") && b["model"].is_string());
            if a.id == "openai" {
                assert_eq!((b["instructions"].as_str(), b["input"].as_array().unwrap().len()), (Some("Правила"), 3));
            } else {
                assert_eq!((b["messages"][0]["role"].as_str(), b["messages"][3]["content"].as_str()), (Some("system"), Some("Как дела")));
            }
        }
    }
    #[test]
    fn chatgpt() {
        for b in [&b""[..], b"f", b"fo", b"foo", &[255, 0, 254, 7]] {
            assert_eq!(unb64(&b64(b)).unwrap(), b);
        }
        assert_eq!(b64(&[255, 239]), "_-8");
        // пример из RFC 7636
        assert_eq!(b64(&[19, 211, 30, 150, 26, 26, 216, 236, 47, 22, 177, 12, 76, 152, 46, 8, 118, 168, 120, 173, 109, 241, 68, 86, 110, 225, 137, 74, 203, 112, 249, 195]), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        let a = callback("GET /auth/callback?code=a%2Bb&state=x&client_id=oaiapp_1&scope=openid+email HTTP/1.1\r\nHost: x").unwrap();
        assert_eq!((a[0].1.as_str(), a[3].1.as_str()), ("a+b", "openid email"));
        assert!(callback("GET /favicon.ico HTTP/1.1").is_none());
        assert!(callback("POST /auth/callback?state=x HTTP/1.1").is_none());
        assert!(callback("GET /auth/callback?state=x&state=y HTTP/1.1").is_none());
        let t = |h: &str| format!("{}.{}.{}", b64(h.as_bytes()), b64(br#"{"sub":"u"}"#), b64(b"sig"));
        assert_eq!(jwt(&t(r#"{"alg":"RS256","kid":"k"}"#)).unwrap().0, "k");
        assert!(jwt(&t(r#"{"alg":"none","kid":"k"}"#)).is_none());
        let v = json!({"iss": "i", "aud": "c", "exp": 1000, "nonce": "n", "sub": "u", "email": "a@b"});
        assert_eq!(claims(&v, "i", "c", "n", 900.0).unwrap(), ("u".into(), "a@b".into()));
        assert!(claims(&v, "z", "c", "n", 900.0).is_err() && claims(&v, "i", "z", "n", 900.0).is_err() && claims(&v, "i", "c", "z", 900.0).is_err() && claims(&v, "i", "c", "n", 2000.0).is_err());
        let ok = "event: response.output_text.delta\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"При\"}\n\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"вет\"}\n\n";
        assert_eq!(stream(&format!("{ok}data: {{\"type\":\"response.completed\",\"response\":{{}}}}\n\n")).unwrap(), "Привет");
        assert!(stream(ok).unwrap_err().contains("оборвался"));
        assert!(stream("data: {\"type\":\"response.failed\",\"response\":{\"error\":{\"code\":\"subscription_sharing_usage_limit_exceeded\"}}}").unwrap_err().contains("лимит"));
        let m = json!({"models": [{"slug": "gpt-6.2-sol", "visibility": "list"}, {"slug": "x-luna", "visibility": "hide"}, {"slug": "gpt-6-luna", "visibility": "list"}]});
        assert_eq!(pick(&m).unwrap(), "gpt-6-luna");
        assert!(pick(&json!({"models": []})).is_none());
        assert_eq!(mask("kassidy@mail.com"), "ka…@mail.com");
        let p = plan("m", "s", &[(true, "q".into())], false);
        assert!(p["stream"] == true && p["store"] == false && p.get("max_output_tokens").is_none() && p.get("reasoning").is_none());
    }
    #[test]
    fn answers() {
        assert_eq!(text(200, &json!({"choices": [{"message": {"content": " Привет\n", "reasoning": "думал"}}]})).unwrap(), "Привет");
        // у OpenAI перед ответом бывает кусок с размышлением
        assert_eq!(text(200, &json!({"output": [{"type": "reasoning", "summary": []}, {"type": "message", "content": [{"type": "output_text", "text": "Привет"}]}]})).unwrap(), "Привет");
        assert!(text(200, &json!({"choices": [{"message": {"content": null}}]})).unwrap_err().contains("Пустой"));
        assert!(text(200, &json!({"error": {"code": 429, "message": "x"}})).unwrap_err().contains("лимит"));
        assert!(text(429, &json!({"error": {"code": "insufficient_quota"}})).unwrap_err().contains("деньги"));
        assert!(text(401, &Value::Null).unwrap_err().contains("не подошёл"));
        assert!(text(404, &json!({"error": {"message": "No endpoints found matching your data policy"}})).unwrap_err().contains("Privacy"));
        assert!(text(418, &json!({"error": {"message": "чайник"}})).unwrap_err().contains("чайник"));
    }
}
