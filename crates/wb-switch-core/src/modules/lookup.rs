//! 账号匹配：按 id、uid、备注、昵称、邮箱、手机号解析目标账号。
//!
//! 命令行 `--switch <账户>` 用这里做模糊匹配；匹配到多个候选时不猜测，直接报错列出，
//! 避免在「关客户端 + 写认证」这种有副作用的动作上切错账号。

use super::account::Account;

/// 匹配失败的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LookupError {
    /// 没有任何账号匹配。
    NotFound(String),
    /// 命中多个账号，需要更精确的标识（每项是 `id  档位  标题` 的展示文本）。
    Ambiguous(Vec<String>),
}

impl LookupError {
    /// 面向终端用户的中文说明。
    pub fn message(&self) -> String {
        match self {
            Self::NotFound(query) => format!("账号不存在：{query}"),
            Self::Ambiguous(items) => {
                let mut text = format!("匹配到 {} 个账号，请用 id 或 uid 指定：", items.len());
                for item in items {
                    text.push_str("\n  ");
                    text.push_str(item);
                }
                text
            }
        }
    }
}

/// 解析目标账号。匹配顺序：id 精确 → uid 精确 → 展示字段精确 → 展示字段包含。
///
/// 精确匹配到多个（例如同一 uid 同时存在于国内版与国际版）也视为歧义，不擅自选一个。
pub fn resolve_account(accounts: &[Account], query: &str) -> Result<Account, LookupError> {
    let query = query.trim();
    if query.is_empty() {
        return Err(LookupError::NotFound(query.to_string()));
    }

    if let Some(account) = accounts.iter().find(|account| account.id == query) {
        return Ok(account.clone());
    }

    let by_uid: Vec<&Account> = accounts
        .iter()
        .filter(|account| account.uid.as_deref() == Some(query))
        .collect();
    if by_uid.len() == 1 {
        return Ok(by_uid[0].clone());
    }
    if by_uid.len() > 1 {
        return Err(LookupError::Ambiguous(describe(&by_uid)));
    }

    let needle = query.to_lowercase();

    let exact: Vec<&Account> = accounts
        .iter()
        .filter(|account| {
            searchable(account)
                .iter()
                .any(|field| field.to_lowercase() == needle)
        })
        .collect();
    if exact.len() == 1 {
        return Ok(exact[0].clone());
    }
    if exact.len() > 1 {
        return Err(LookupError::Ambiguous(describe(&exact)));
    }

    let fuzzy: Vec<&Account> = accounts
        .iter()
        .filter(|account| {
            searchable(account)
                .iter()
                .any(|field| field.to_lowercase().contains(&needle))
        })
        .collect();
    match fuzzy.len() {
        0 => Err(LookupError::NotFound(query.to_string())),
        1 => Ok(fuzzy[0].clone()),
        _ => Err(LookupError::Ambiguous(describe(&fuzzy))),
    }
}

/// 参与匹配的展示字段：标题、备注、昵称、邮箱、手机号、uid、域名。
fn searchable(account: &Account) -> Vec<String> {
    let mut fields = vec![account.title()];
    for text in [
        &account.note,
        &account.nickname,
        &account.email,
        &account.phone,
        &account.uid,
        &account.domain,
    ]
    .into_iter()
    .flatten()
    {
        if !text.trim().is_empty() {
            fields.push(text.clone());
        }
    }
    fields
}

fn describe(items: &[&Account]) -> Vec<String> {
    items
        .iter()
        .map(|account| {
            format!(
                "{}  {}  {}",
                account.id,
                account.variant.label(),
                account.title()
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::variant::Variant;
    use serde_json::Value;

    fn account(
        id: &str,
        variant: Variant,
        uid: &str,
        nickname: &str,
        note: Option<&str>,
    ) -> Account {
        let mut account = Account::blank(variant);
        account.id = id.to_string();
        account.uid = Some(uid.to_string());
        account.nickname = Some(nickname.to_string());
        account.note = note.map(str::to_string);
        account.access_token = Value::String(format!("AT-{id}"));
        account
    }

    fn sample() -> Vec<Account> {
        vec![
            account("id-1", Variant::Cn, "uid-1", "verselet", Some("工作号")),
            account("id-2", Variant::Ai, "uid-2", "huerz", None),
        ]
    }

    #[test]
    fn resolves_by_exact_id_and_uid() {
        let accounts = sample();
        assert_eq!(resolve_account(&accounts, "id-2").unwrap().id, "id-2");
        assert_eq!(resolve_account(&accounts, "uid-1").unwrap().id, "id-1");
    }

    #[test]
    fn resolves_by_note_nickname_and_fuzzy_text() {
        let accounts = sample();
        assert_eq!(resolve_account(&accounts, "工作号").unwrap().id, "id-1");
        assert_eq!(resolve_account(&accounts, "HUERZ").unwrap().id, "id-2");
        assert_eq!(resolve_account(&accounts, "huer").unwrap().id, "id-2");
    }

    #[test]
    fn reports_not_found() {
        let accounts = sample();
        assert!(matches!(
            resolve_account(&accounts, "nobody"),
            Err(LookupError::NotFound(query)) if query == "nobody"
        ));
        assert!(matches!(
            resolve_account(&accounts, "  "),
            Err(LookupError::NotFound(_))
        ));
    }

    #[test]
    fn reports_ambiguous_instead_of_guessing() {
        let accounts = vec![
            account("id-1", Variant::Cn, "uid-1", "alpha", None),
            account("id-2", Variant::Cn, "uid-2", "alpha", None),
        ];
        let error = resolve_account(&accounts, "alpha").unwrap_err();
        match error {
            LookupError::Ambiguous(items) => {
                assert_eq!(items.len(), 2);
                assert!(error_text(&items).contains("id-1"));
                assert!(error_text(&items).contains("id-2"));
            }
            other => panic!("expected ambiguous, got {other:?}"),
        }
    }

    #[test]
    fn same_uid_across_variants_is_ambiguous() {
        let accounts = vec![
            account("id-cn", Variant::Cn, "shared", "a", None),
            account("id-ai", Variant::Ai, "shared", "b", None),
        ];
        assert!(matches!(
            resolve_account(&accounts, "shared"),
            Err(LookupError::Ambiguous(_))
        ));
    }

    fn error_text(items: &[String]) -> String {
        items.join("\n")
    }
}
