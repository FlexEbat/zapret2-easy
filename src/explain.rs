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
        "drop" => crate::i18n::tr(
            en,
            "Отбрасывает исходный пакет, чтобы до сервера дошли только его части",
            "Drops the original packet so that only its pieces reach the server",
        ),
        "send" => crate::i18n::tr(
            en,
            "Отправляет копию пакета, при необходимости изменённую",
            "Sends a copy of the packet, changed when needed",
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

    const TECHNIQUES: [&str; 18] = [
        "drop",
        "send",
        "fake",
        "multisplit",
        "multidisorder",
        "fakedsplit",
        "fakeddisorder",
        "hostfakesplit",
        "syndata",
        "oob",
        "tcpseg",
        "udplen",
        "ipfrag2",
        "wssize",
        "http_hostcase",
        "http_domcase",
        "http_methodeol",
        "http_unixeol",
    ];

    #[test]
    fn every_known_technique_has_its_own_note_in_both_languages() {
        for name in TECHNIQUES {
            let (ru, en) = (base(name, false), base(name, true));
            assert_ne!(ru, en, "{name}");
            for note in [&ru, &en] {
                assert!(
                    !note.contains(name) && !note.contains('"'),
                    "{name}: {note}"
                );
            }
        }
    }

    #[test]
    fn an_unknown_technique_keeps_its_name_in_quotes() {
        for en in [false, true] {
            assert!(base("zzz", en).ends_with("\"zzz\""));
        }
        assert_ne!(base("zzz", false), base("zzz", true));
    }

    #[test]
    fn every_known_parameter_gets_a_note_and_unknown_ones_get_none() {
        let known = [
            "tcp_md5",
            "badsum",
            "badseq",
            "ip_ttl=4",
            "ip_autottl=-1,3-20",
            "repeats=6",
            "pos=1,midsld",
            "tcp_seq=2",
            "seqovl=681",
            "blob=fake_default_tls",
        ];
        for p in known {
            let (ru, en) = (param(p, false).unwrap(), param(p, true).unwrap());
            assert_ne!(ru, en, "{p}");
            if let Some((_, v)) = p.split_once('=') {
                if !p.starts_with("ip_autottl") {
                    assert!(ru.contains(v) && en.contains(v), "{p}");
                }
            }
        }
        for p in ["zzz", "zzz=1", ""] {
            assert!(param(p, true).is_none(), "{p:?}");
        }
    }

    #[test]
    fn payload_notes_cover_the_known_names_and_fall_back_to_the_value() {
        for v in ["tls_client_hello", "quic_initial", "http_req"] {
            let (ru, en) = (payload(v, false), payload(v, true));
            assert_ne!(ru, en, "{v}");
            assert!(!en.contains(v), "{en}");
        }
        for en in [false, true] {
            assert!(payload("other", en).ends_with("other"));
        }
    }

    #[test]
    fn describe_joins_parameter_notes_and_ignores_other_arguments() {
        let lines = describe("--filter-tcp=443 --lua-desync=syndata --lua-desync=fake:tcp_md5:zzz --payload=http_req", true);
        assert_eq!(lines.len(), 3);
        assert!(!lines[0].contains('('));
        assert!(lines[1].contains("(deliberately wrong MD5") && !lines[1].contains(';'));
        let two = describe("--lua-desync=fake:badsum:badseq", true);
        assert!(two[0].contains("; "), "{two:?}");
        assert!(describe("", true).is_empty());
    }

    #[test]
    fn s2_10_every_sweep_strategy_has_a_description_in_both_languages() {
        for level in 0..4 {
            let all: Vec<String> = crate::sweep::tls_candidates(level)
                .into_iter()
                .chain(crate::sweep::quic_candidates(level))
                .collect();
            for args in all {
                let (ru, en) = (describe(&args, false), describe(&args, true));
                assert!(!ru.is_empty() && !en.is_empty(), "{args}");
                assert_eq!(ru.len(), en.len(), "{args}");
                for (a, b) in ru.iter().zip(&en) {
                    assert!(!a.trim().is_empty() && !b.trim().is_empty(), "{args}");
                    assert_ne!(a, b, "{args}");
                }
            }
        }
    }

    #[test]
    fn s2_10_no_description_falls_back_to_a_bare_technique_name() {
        for level in 0..4 {
            for args in crate::sweep::tls_candidates(level)
                .into_iter()
                .chain(crate::sweep::quic_candidates(level))
            {
                for line in describe(&args, true) {
                    assert!(!line.starts_with("Technique \""), "{args}: {line}");
                }
            }
        }
    }
}
