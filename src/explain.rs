//! Short plain-language notes on strategy parameters.

fn base(name: &str, en: bool) -> String {
    let text: &str = match name {
        "fake" => crate::i18n::tr(
            en,
            "Отправляет поддельный пакет перед настоящим, DPI разбирает подделку и сбивается",
            "Sends a decoy packet before the real one so DPI gets misled",
        ),
        "multisplit" => crate::i18n::tr(
            en,
            "Режет запрос на несколько TCP-сегментов",
            "Splits the request into several TCP segments",
        ),
        "multidisorder" => crate::i18n::tr(
            en,
            "Режет запрос на сегменты и отправляет их в обратном порядке",
            "Splits the request into segments and sends them in reverse order",
        ),
        "fakedsplit" => crate::i18n::tr(
            en,
            "Режет запрос и вставляет поддельные части между настоящими",
            "Splits the request and inserts fake parts between the real ones",
        ),
        "fakeddisorder" => crate::i18n::tr(
            en,
            "То же, но сегменты уходят в обратном порядке",
            "Same, but segments are sent in reverse order",
        ),
        "hostfakesplit" => crate::i18n::tr(
            en,
            "Подставляет поддельное имя хоста и режет запрос по нему",
            "Inserts a fake host name and splits the request around it",
        ),
        "syndata" => crate::i18n::tr(
            en,
            "Кладёт данные в SYN-пакет",
            "Puts data into the SYN packet",
        ),
        "oob" => crate::i18n::tr(
            en,
            "Отправляет байт внеполосных (urgent) данных",
            "Sends an out-of-band (urgent) byte",
        ),
        "tcpseg" => crate::i18n::tr(
            en,
            "Отправляет заданный фрагмент TCP-потока",
            "Sends a chosen fragment of the TCP stream",
        ),
        "udplen" => crate::i18n::tr(
            en,
            "Меняет длину UDP-пакета",
            "Changes the UDP packet length",
        ),
        "ipfrag2" => crate::i18n::tr(en, "Фрагментирует IP-пакет", "Fragments the IP packet"),
        "wssize" => crate::i18n::tr(en, "Меняет размер TCP-окна", "Changes the TCP window size"),
        "http_hostcase" => crate::i18n::tr(
            en,
            "Меняет регистр заголовка Host",
            "Changes the case of the Host header",
        ),
        "http_domcase" => crate::i18n::tr(
            en,
            "Меняет регистр домена в заголовке Host",
            "Changes the case of the domain in Host",
        ),
        "http_methodeol" => crate::i18n::tr(
            en,
            "Добавляет перевод строки перед методом HTTP",
            "Adds a line break before the HTTP method",
        ),
        "http_unixeol" => {
            crate::i18n::tr(en, "Использует LF вместо CRLF", "Uses LF instead of CRLF")
        }
        _ => return format!("{} \"{name}\"", crate::i18n::tr(en, "Приём", "Technique")),
    };
    text.into()
}

fn param(p: &str, en: bool) -> Option<String> {
    let (k, v) = p.split_once('=').unwrap_or((p, ""));
    let s = match k {
        "tcp_md5" => crate::i18n::tr(
            en,
            "заведомо неверная MD5-опция: сервер отбросит подделку",
            "deliberately wrong MD5 option: the server drops the decoy",
        )
        .to_string(),
        "badsum" => crate::i18n::tr(en, "неверная контрольная сумма", "bad checksum").to_string(),
        "badseq" => {
            crate::i18n::tr(en, "неверный порядковый номер", "bad sequence number").to_string()
        }
        "ip_ttl" => format!(
            "TTL {v}: {}",
            crate::i18n::tr(
                en,
                "пакет не дойдёт до сервера",
                "packet will not reach the server"
            )
        ),
        "ip_autottl" => crate::i18n::tr(
            en,
            "TTL подбирается автоматически",
            "TTL is chosen automatically",
        )
        .to_string(),
        "repeats" => format!("{} {v}", crate::i18n::tr(en, "повторов:", "repeats:")),
        "pos" => format!(
            "{} {v}",
            crate::i18n::tr(en, "позиции разреза:", "split positions:")
        ),
        "tcp_seq" => format!("{} {v}", crate::i18n::tr(en, "сдвиг seq:", "seq offset:")),
        "seqovl" => format!(
            "{} {v} {}",
            crate::i18n::tr(en, "перекрытие:", "overlap:"),
            crate::i18n::tr(en, "байт", "bytes")
        ),
        "blob" => format!("{} {v}", crate::i18n::tr(en, "содержимое:", "payload:")),
        _ => return None,
    };
    Some(s)
}

fn payload(v: &str, en: bool) -> String {
    let text: &str = match v {
        "tls_client_hello" => crate::i18n::tr(
            en,
            "Применяется к первому пакету TLS (ClientHello)",
            "Applies to the first TLS packet (ClientHello)",
        ),
        "quic_initial" => crate::i18n::tr(
            en,
            "Применяется к первому пакету QUIC (Initial)",
            "Applies to the first QUIC packet (Initial)",
        ),
        "http_req" => crate::i18n::tr(
            en,
            "Применяется к HTTP-запросу",
            "Applies to the HTTP request",
        ),
        _ => {
            return format!(
                "{} {v}",
                crate::i18n::tr(en, "Применяется к данным:", "Applies to payload:")
            )
        }
    };
    text.into()
}

/// Lines that describe each technique of a strategy.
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
