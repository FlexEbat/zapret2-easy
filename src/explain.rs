//! Короткие пояснения к параметрам стратегии на человеческом языке.

fn base(name: &str, en: bool) -> String {
    let (ru, e): (&str, &str) = match name {
        "fake" => (
            "Отправляет поддельный пакет перед настоящим, DPI разбирает подделку и сбивается",
            "Sends a decoy packet before the real one so DPI gets misled",
        ),
        "multisplit" => (
            "Режет запрос на несколько TCP-сегментов",
            "Splits the request into several TCP segments",
        ),
        "multidisorder" => (
            "Режет запрос на сегменты и отправляет их в обратном порядке",
            "Splits the request into segments and sends them in reverse order",
        ),
        "fakedsplit" => (
            "Режет запрос и вставляет поддельные части между настоящими",
            "Splits the request and inserts fake parts between the real ones",
        ),
        "fakeddisorder" => (
            "То же, но сегменты уходят в обратном порядке",
            "Same, but segments are sent in reverse order",
        ),
        "hostfakesplit" => (
            "Подставляет поддельное имя хоста и режет запрос по нему",
            "Inserts a fake host name and splits the request around it",
        ),
        "syndata" => ("Кладёт данные в SYN-пакет", "Puts data into the SYN packet"),
        "oob" => (
            "Отправляет байт внеполосных (urgent) данных",
            "Sends an out-of-band (urgent) byte",
        ),
        "tcpseg" => (
            "Отправляет заданный фрагмент TCP-потока",
            "Sends a chosen fragment of the TCP stream",
        ),
        "udplen" => ("Меняет длину UDP-пакета", "Changes the UDP packet length"),
        "ipfrag2" => ("Фрагментирует IP-пакет", "Fragments the IP packet"),
        "wssize" => ("Меняет размер TCP-окна", "Changes the TCP window size"),
        "http_hostcase" => (
            "Меняет регистр заголовка Host",
            "Changes the case of the Host header",
        ),
        "http_domcase" => (
            "Меняет регистр домена в заголовке Host",
            "Changes the case of the domain in Host",
        ),
        "http_methodeol" => (
            "Добавляет перевод строки перед методом HTTP",
            "Adds a line break before the HTTP method",
        ),
        "http_unixeol" => ("Использует LF вместо CRLF", "Uses LF instead of CRLF"),
        _ => {
            return if en {
                format!("Technique \"{name}\"")
            } else {
                format!("Приём «{name}»")
            }
        }
    };
    if en {
        e.into()
    } else {
        ru.into()
    }
}

fn param(p: &str, en: bool) -> Option<String> {
    let (k, v) = p.split_once('=').unwrap_or((p, ""));
    let s = match (k, en) {
        ("tcp_md5", false) => "заведомо неверная MD5-опция: сервер отбросит подделку".to_string(),
        ("tcp_md5", true) => {
            "deliberately wrong MD5 option: the server drops the decoy".to_string()
        }
        ("badsum", false) => "неверная контрольная сумма".to_string(),
        ("badsum", true) => "bad checksum".to_string(),
        ("badseq", false) => "неверный порядковый номер".to_string(),
        ("badseq", true) => "bad sequence number".to_string(),
        ("ip_ttl", false) => format!("TTL {v}: пакет не дойдёт до сервера"),
        ("ip_ttl", true) => format!("TTL {v}: packet will not reach the server"),
        ("ip_autottl", false) => "TTL подбирается автоматически".to_string(),
        ("ip_autottl", true) => "TTL is chosen automatically".to_string(),
        ("repeats", false) => format!("повторов: {v}"),
        ("repeats", true) => format!("repeats: {v}"),
        ("pos", false) => format!("позиции разреза: {v}"),
        ("pos", true) => format!("split positions: {v}"),
        ("tcp_seq", false) => format!("сдвиг seq: {v}"),
        ("tcp_seq", true) => format!("seq offset: {v}"),
        ("seqovl", false) => format!("перекрытие: {v} байт"),
        ("seqovl", true) => format!("overlap: {v} bytes"),
        ("blob", false) => format!("содержимое: {v}"),
        ("blob", true) => format!("payload: {v}"),
        _ => return None,
    };
    Some(s)
}

fn payload(v: &str, en: bool) -> String {
    let (ru, e) = match v {
        "tls_client_hello" => (
            "Применяется к первому пакету TLS (ClientHello)",
            "Applies to the first TLS packet (ClientHello)",
        ),
        "quic_initial" => (
            "Применяется к первому пакету QUIC (Initial)",
            "Applies to the first QUIC packet (Initial)",
        ),
        "http_req" => ("Применяется к HTTP-запросу", "Applies to the HTTP request"),
        _ => {
            return if en {
                format!("Applies to payload: {v}")
            } else {
                format!("Применяется к данным: {v}")
            }
        }
    };
    if en {
        e.into()
    } else {
        ru.into()
    }
}

/// Строки с описанием каждого приёма в стратегии.
pub fn describe(args: &str, en: bool) -> Vec<String> {
    let mut out = Vec::new();
    for tok in crate::cmds::split_args(args) {
        if let Some(v) = tok.strip_prefix("--lua-desync=") {
            let mut it = v.split(':');
            let name = it.next().unwrap_or("");
            let notes: Vec<String> = it.filter_map(|p| param(p, en)).collect();
            let b = base(name, en);
            out.push(if notes.is_empty() {
                b
            } else {
                format!("{b} ({})", notes.join("; "))
            });
        } else if let Some(v) = tok.strip_prefix("--payload=") {
            out.push(payload(v, en));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_ru_and_en() {
        let a = "--payload=tls_client_hello --lua-desync=fake:blob=fake_default_tls:tcp_md5 --lua-desync=multidisorder:pos=1,midsld";
        let ru = describe(a, false);
        assert_eq!(ru.len(), 3);
        assert!(ru[1].contains("MD5"));
        let en = describe(a, true);
        assert!(en[2].contains("reverse order") && en[2].contains("1,midsld"));
    }

    #[test]
    fn unknown_technique() {
        assert!(describe("--lua-desync=zzz", true)[0].contains("zzz"));
    }
}
