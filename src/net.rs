//! Tiny HTTP for the leaderboard: a request starts at once and is polled each frame. Desktop sends it with
//! `ureq` on a thread; the web build uses the page's `fetch` through the `btb_http` plugin in web/index.html.
//! Tests never touch the network: every request fails straight away.

#[cfg(all(test, not(target_arch = "wasm32")))]
use ureq as _; // only the real requests use it

/// A request in flight. `poll` gives the body of a 2xx reply, or a short error, once it's back.
pub struct Pending {
    #[cfg(all(not(target_arch = "wasm32"), not(test)))]
    slot: std::sync::Arc<std::sync::Mutex<Option<Result<String, String>>>>,
    #[cfg(all(target_arch = "wasm32", not(test)))]
    id: u32,
    done: Option<Result<String, String>>,
}

impl Pending {
    pub fn poll(&mut self) -> Option<&Result<String, String>> {
        if self.done.is_none() {
            #[cfg(all(not(target_arch = "wasm32"), not(test)))]
            {
                self.done = self.slot.lock().ok().and_then(|mut s| s.take());
            }
            #[cfg(all(target_arch = "wasm32", not(test)))]
            {
                self.done = wasm::poll(self.id);
            }
        }
        self.done.as_ref()
    }
}

/// Starts `method url` with these headers and an optional JSON body.
pub fn request(method: &str, url: &str, headers: &[(&str, &str)], body: Option<String>) -> Pending {
    #[cfg(test)]
    {
        let _ = (method, url, headers, body);
        Pending { done: Some(Err("no network in tests".into())) }
    }
    #[cfg(all(not(target_arch = "wasm32"), not(test)))]
    {
        let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
        let (out, method, url) = (slot.clone(), method.to_owned(), url.to_owned());
        let headers: Vec<(String, String)> = headers.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        std::thread::spawn(move || {
            let mut req = ureq::request(&method, &url).timeout(std::time::Duration::from_secs(10));
            for (k, v) in &headers {
                req = req.set(k, v);
            }
            let reply = match body {
                Some(b) => req.set("Content-Type", "application/json").send_string(&b),
                None => req.call(),
            };
            let result = match reply {
                Ok(r) => r.into_string().map_err(|e| e.to_string()),
                Err(ureq::Error::Status(code, r)) => Err(format!("{code}: {}", r.into_string().unwrap_or_default())),
                Err(e) => Err(e.to_string()),
            };
            if let Ok(mut s) = out.lock() {
                *s = Some(result);
            }
        });
        Pending { slot, done: None }
    }
    #[cfg(all(target_arch = "wasm32", not(test)))]
    {
        let headers: String = headers.iter().map(|(k, v)| format!("{k}: {v}\n")).collect();
        Pending { id: wasm::start(method, url, &headers, body.as_deref().unwrap_or("")), done: None }
    }
}

#[cfg(all(target_arch = "wasm32", not(test)))]
mod wasm {
    #[link(wasm_import_module = "env")]
    extern "C" {
        fn btb_http(method: *const u8, method_len: u32, url: *const u8, url_len: u32, headers: *const u8, headers_len: u32, body: *const u8, body_len: u32) -> u32;
        fn btb_http_poll(id: u32, ptr: *mut u8, cap: u32) -> i32;
    }

    pub fn start(method: &str, url: &str, headers: &str, body: &str) -> u32 {
        unsafe { btb_http(method.as_ptr(), method.len() as u32, url.as_ptr(), url.len() as u32, headers.as_ptr(), headers.len() as u32, body.as_ptr(), body.len() as u32) }
    }

    /// The reply comes back as "<status>\n<body>"; -1 while it's still on its way.
    pub fn poll(id: u32) -> Option<Result<String, String>> {
        let len = unsafe { btb_http_poll(id, std::ptr::null_mut(), 0) };
        if len < 0 {
            return None;
        }
        let mut buf = vec![0u8; len as usize];
        unsafe { btb_http_poll(id, buf.as_mut_ptr(), buf.len() as u32) };
        let text = String::from_utf8_lossy(&buf).into_owned();
        let (status, body) = text.split_once('\n').unwrap_or((&text, ""));
        match status.parse::<u32>() {
            Ok(200..=299) => Some(Ok(body.to_owned())),
            Ok(code) => Some(Err(format!("{code}: {body}"))),
            Err(_) => Some(Err(body.to_owned())),
        }
    }
}
