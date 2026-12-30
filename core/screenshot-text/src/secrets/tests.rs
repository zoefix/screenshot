use std::iter;

use super::SecretKind::{Card, Email, Key, Phone};
use super::*;

const MIXED: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

/// Letters without a meaning, always the same ones. Nothing here is a real key, and nothing in this file looks like
/// one.
fn random(alphabet: &str, length: usize) -> String {
    let alphabet: Vec<char> = alphabet.chars().collect();
    let states = iter::successors(Some(0x2545_F491_u32), |&state| {
        let state = state ^ (state << 13);
        let state = state ^ (state >> 17);
        Some(state ^ (state << 5))
    });
    states.skip(1).take(length).map(|state| alphabet[state as usize % alphabet.len()]).collect()
}

/// What was found, as the text that the places lead to.
fn found(text: &str) -> Vec<(SecretKind, String)> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let words = |span: SecretSpan| String::from_utf16(&units[span.start as usize..span.end as usize]).unwrap();
    find_secrets(text).into_iter().map(|span| (span.kind, words(span))).collect()
}

fn finds(kind: SecretKind, text: &str, secret: &str) {
    assert_eq!(found(text), [(kind, secret.to_owned())], "{text}");
}

fn finds_nothing(text: &str) {
    let found = found(text);
    assert!(found.is_empty(), "{found:?} in {text}");
}

#[test]
fn finds_addresses() {
    for (text, address) in [
        ("Write to anna.k+news@mail.example.co.uk.", "anna.k+news@mail.example.co.uk"),
        ("請寄到user@example.com，謝謝", "user@example.com"),
        ("联系人：li_wei@example.cn（工作日）", "li_wei@example.cn"),
        ("メールはtaro-y@example.jpまで", "taro-y@example.jp"),
        ("이메일: kim@example.kr", "kim@example.kr"),
        ("<Jürgen@example.de>", "Jürgen@example.de"),
        ("info＠example．com", "info＠example．com"),
    ] {
        finds(Email, text, address);
    }
}

#[test]
fn other_at_signs_are_no_addresses() {
    for text in ["@name", "a@b", "me@localhost", "one @ example.com", "icon@2x.png", "react@18.2.0", "a@b..com"] {
        finds_nothing(text);
    }
    finds_nothing("git@github.com:zoefix/screenshot.git");
    finds_nothing("ssh://git@example.com/path");
}

#[test]
fn finds_phone_numbers_as_people_write_them() {
    let international = [
        "+886 912 345 678",
        "+886-2-2345-6789",
        "+886912345678",
        "+86 138 0013 8000",
        "+81 (0)3-1234-5678",
        "+81-90-1234-5678",
        "+82 10-1234-5678",
        "+1 (415) 555-2671",
        "+1 415.555.2671",
        "+44 20 7946 0958",
    ];
    let taiwan = [
        "0912345678",
        "0912-345-678",
        "0912 345 678",
        "02-2345-6789",
        "(02) 2345-6789",
        "(02)23456789",
        "049-2345678",
        "037-123-456",
        "0800-123-456",
        "02-2345-6789 #123",
        "03-1234567 分機 12",
    ];
    let china = ["13800138000", "138 0013 8000", "138-0013-8000", "010-12345678", "0755-12345678", "400-810-8888"];
    let japan = ["090-1234-5678", "03-1234-5678", "045-123-4567", "0120-123-456", "０３－１２３４－５６７８"];
    let america = ["(415) 555-2671", "415-555-2671", "415.555.2671", "1-800-555-0199"];
    for number in [&international[..], &taiwan, &china, &japan, &america].concat() {
        finds(Phone, number, number);
        finds(Phone, &format!("聯絡：{number}（週一到週五）"), number);
        finds(Phone, &format!("Call {number}, any time."), number);
    }
}

#[test]
fn a_label_makes_a_number_a_phone() {
    for (text, number) in [
        ("Tel: 2345 6789", "2345 6789"),
        ("Phone 4155552671", "4155552671"),
        ("電話：23456789", "23456789"),
        ("请拨打13800138000转123", "13800138000转123"),
        ("Fax 02-2345-6789 ext. 45", "02-2345-6789 ext. 45"),
    ] {
        finds(Phone, text, number);
    }
    let both = ["0911-222-333", "0922-333-444"];
    assert_eq!(found(&both.join("/")), both.map(|number| (Phone, number.to_owned())));
}

#[test]
fn other_numbers_are_no_phones() {
    for text in [
        "2026-12-29",
        "01-12-2026 09:30",
        "29.12.2026",
        "12/29/2026",
        "2026-12-29 14:20:36",
        "14:20:36.123456",
        "macOS 27.2.1 (26B131)",
        "10.0.19045.3803",
        "192.168.100.200",
        "NT$12,345,678",
        "$1234.56",
        "1.234.567,89",
        "3.14159265358979",
        "1798531200",
        "1234567890",
        "Order 4155552671",
        "訂單編號：13800138000",
        "单号 13912345678",
        "注文番号 090-1234-5678",
        "ISBN 978-7-111-12345-6",
        "114-1234567-1234567",
        "#0912345678",
        "A0912345678",
        "https://example.com/0912345678",
        "Tue Dec 29 13:20:09 2026 -0800",
        "100-200-3000",
        "0000-000-000",
        "2560 1440 5120 2880",
        "1 2 3 4 5 6 7 8 9 10 11 12",
        "5120 × 2880",
    ] {
        finds_nothing(text);
    }
}

#[test]
fn finds_cards() {
    let numbers = [
        "4111 1111 1111 1111",
        "4111111111111111",
        "5555-5555-5555-4444",
        "3782 822463 10005",
        "4222222222222",
        "6212345678901234569",
    ];
    for number in numbers {
        finds(Card, number, number);
        finds(Card, &format!("卡號：{number}，有效期 12/27"), number);
    }
    finds(Card, "VISA 4111 1111 1111 1111 12/27", "4111 1111 1111 1111");
    // The label makes up for a digit that was misread.
    finds(Card, "Card number: 4111 1111 1111 1112", "4111 1111 1111 1112");
}

#[test]
fn other_long_numbers_are_no_cards() {
    for text in [
        "4111 1111 1111 1112",
        "1234 5678 9012 3456",
        "4111 1111 1111",
        "1798531200000",
        "2026122914203612",
        "A4111111111111111",
        "4111.1111.1111.1111",
    ] {
        finds_nothing(text);
    }
}

#[test]
fn finds_keys_by_how_they_begin() {
    for (prefix, _) in key::PREFIXES {
        let key = prefix.to_string() + &random(MIXED, 40);
        finds(Key, &key, &key);
        finds(Key, &format!("金鑰是{key}。"), &key);
        finds(Key, &format!("use {key}, then go on"), &key);
    }
    finds_nothing(&["sk", "-learn-is-a-library-for-everybody"].concat());
    finds_nothing(&["gh", "p_short1"].concat());
}

#[test]
fn finds_tokens_and_private_keys() {
    let part = |length: usize| ["ey", "J", &random(MIXED, length)].concat();
    let token = [part(20), part(40), random(MIXED, 43)].join(".");
    finds(Key, &format!("Cookie {token}; Path"), &token);

    let mark = |word: &str| ["-----", word, " RSA PRI", "VATE KEY-----\n"].concat();
    let line = random(&format!("{MIXED}+/"), 64);
    let body = format!("Proc-Type: 4,ENCRYPTED\n\n{line}\n{line}\nc3VtbWVy==\n");
    let block = [mark("BEGIN"), body, mark("END")].concat();
    let block = block.trim_end();
    finds(Key, &format!("Keep this:\n{block}\nand nothing else"), block);
    // Only the upper part is in the picture.
    finds(Key, &block[..150], &block[..150]);
}

#[test]
fn finds_what_follows_a_label() {
    for (text, secret) in [
        ("password: hunter2", "hunter2"),
        ("Password：Tr0ub4dor&3", "Tr0ub4dor&3"),
        ("Password\nhunter2", "hunter2"),
        ("Wi-Fi password:\n  hunter2\nNetwork", "hunter2"),
        ("DB_PASSWORD=correct", "correct"),
        ("password: MyPassword", "MyPassword"),
        ("password: tr0ub(4dor", "tr0ub(4dor"),
        ("password: 'open(sesame'", "open(sesame"),
        ("{ \"password\": \"open sesame\", \"id\": 7 }", "open sesame"),
        ("\"api_key\": \"abcdefgh\",", "abcdefgh"),
        ("client-secret = 'a1b2c3d4';", "a1b2c3d4"),
        ("mysql --password s3cret -u root", "s3cret"),
        ("密碼：abc123", "abc123"),
        ("密码是 abc123", "abc123"),
        ("帳號 user01 密碼 pass1234", "pass1234"),
        ("密碼abc123，請勿外流", "abc123"),
        ("パスワードは「himitsu」です", "himitsu"),
        ("비밀번호: qwer1234", "qwer1234"),
        ("PIN: 1234", "1234"),
        ("您的驗證碼是 482913", "482913"),
        ("验证码：482913，五分钟内有效", "482913"),
        ("認証コード 482913", "482913"),
        ("Your verification code is 482913.", "482913"),
        ("https://anna:geheim@example.com/", "geheim"),
    ] {
        finds(Key, text, secret);
    }
    let token = random(MIXED, 24);
    finds(Key, &format!("Authorization: Bearer {token}"), &token);
}

#[test]
fn a_label_alone_is_no_secret() {
    for text in [
        "Password: ••••••••",
        "Password: must be at least 8 characters",
        "Password required",
        "Forgot password?\nSign in",
        "Password\nShow",
        "password: null",
        "password: string",
        "token: true",
        "密碼：錯誤",
        "密碼 2026/12/29 更新",
        "密碼與 2FA 設定",
        "Passwords: 12 saved",
        "Shipping: 1234",
        "api_key=${API_KEY}",
        "apiKey: process.env.API_KEY",
        "let token = scanner.next_token(true)?;",
        "self.password = password",
        "secret = settings.client_secret",
        "token = access_token",
        "pass::<Everything, Else>(first)",
        "password: newPassword,",
        "The password is wrong",
        "Verification code sent",
    ] {
        finds_nothing(text);
    }
}

#[test]
fn finds_long_random_strings() {
    let license = random("ABCDEFGHIJKLMNOPQRSTUVWXYZ234567", 25);
    let license = [&license[..5], &license[5..10], &license[10..15], &license[15..20], &license[20..]].join("-");
    let hash = random("0123456789abcdef", 40);
    for key in [random(MIXED, 24), random("abcdefghijklmnopqrstuvwxyz0123456789", 32), hash, license] {
        finds(Key, &key, &key);
        finds(Key, &format!("https://example.com/files/{key}/open?a=1"), &key);
    }
}

#[test]
fn names_and_paths_are_not_random() {
    for text in [
        "recognitionLanguagesAndMore",
        "NSXPCConnectionInvalidationHandler2026",
        "AppleSiliconM5Pro2026Edition",
        "x86_64-apple-darwin23.6.0",
        "/Volumes/Data/Developer/rust/screenshot/core/target",
        "screenshot-2026-12-29-at-14-20-36",
        "123e4567-e89b-12d3-a456-426614174000",
        "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1",
        "0x9E37_79B9_7F4A_7C15",
        "abc123def",
        "================================",
    ] {
        finds_nothing(text);
    }
}

#[test]
fn hashes_that_say_so_are_no_secrets() {
    let hash = random("0123456789abcdef", 40);
    for label in ["commit ", "checksum = \"", "\"sha\": \"", "SHA256:", "sha512-", "checksum: sha256:"] {
        finds_nothing(&format!("{label}{hash}"));
    }
    finds_nothing(&format!("https://example.com/name/project/commit/{hash}"));
    finds(Key, &format!("https://example.com/?gist={hash}"), &hash);
    finds(Key, &format!("0x{hash}"), &format!("0x{hash}"));
}

#[test]
fn reports_everything_in_order_and_once() {
    let text = "😀 Anna, anna@example.com\n0912-345-678\n4111 1111 1111 1111\npassword: anna@example.com";
    let expected = [
        (Email, "anna@example.com"),
        (Phone, "0912-345-678"),
        (Card, "4111 1111 1111 1111"),
        (Key, "anna@example.com"),
    ];
    assert_eq!(found(text), expected.map(|(kind, secret)| (kind, secret.to_owned())));
    assert_eq!(find_secrets(text)[0].start, 9);
    finds_nothing("");
}

#[test]
fn hostile_texts_take_no_longer_than_others() {
    let begin = ["-BEGIN PRI", "VATE KEY "].concat();
    let numbers = ["9", "1 ", "4111 ", "0-", "+"];
    let words = ["@", "a@", "a1", "sk-", "eyJ.", "password:", "://a:", "密碼", "\n", &begin];
    for piece in numbers.into_iter().chain(words) {
        let text = piece.repeat(40_000 / piece.len());
        let length = text.encode_utf16().count() as u32;
        let spans = find_secrets(&text);
        assert!(spans.iter().all(|span| span.start < span.end && span.end <= length), "{piece:?}");
        assert!(spans.windows(2).all(|pair| pair[0].end <= pair[1].start), "{piece:?}");
    }
}
