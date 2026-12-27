//! Plan de Terraform, confirmación de apply y revisiones de Git (🧪 Quinn).

use terminal::State;
use terminal::plan::{self, Kind};
use terminal::review::{self, Action, Provider};

const PLAN: &str = r#"{"resource_changes":[
 {"address":"aws_db_instance.main","type":"aws_db_instance","change":{"actions":["delete","create"],
  "before":{"engine":"15","password":"viejo-secreto","copia":"viejo-secreto","url":"db://u:viejo-secreto@h","api_token":"sin-marca-secreto"},"after":{"engine":"16","password":"nuevo-secreto","copia":"nuevo-secreto"},
  "before_sensitive":{"password":true},"after_sensitive":{"password":true},"after_unknown":{"arn":true}}},
 {"address":"aws_security_group.web","type":"aws_security_group","change":{"actions":["create"],
  "before":null,"after":{"ingress":[{"cidr_blocks":["0.0.0.0/0"]}]},"after_sensitive":{},"after_unknown":{}}},
 {"address":"null_resource.igual","type":"null_resource","change":{"actions":["no-op"]}}
]}"#;

#[test]
fn plan_is_summarised_with_risks_and_without_secrets() {
    let p = plan::parse(PLAN).expect("plan");
    assert_eq!((p.add, p.change, p.destroy, p.replace), (1, 0, 0, 1));
    assert_eq!(p.resources.len(), 2);
    assert_eq!(p.resources[0].kind, Kind::Replace);
    assert!(p.risks.iter().any(|r| r.contains("aws_db_instance.main")));
    assert!(p.risks.iter().any(|r| r.contains("0.0.0.0/0")));
    let text = format!("{p:?}");
    assert!(!text.contains("secreto"), "{text}");
    assert!(text.contains("(sensible)"));
}

#[test]
fn invalid_json_is_an_error() {
    assert!(plan::parse("Error: algo").is_err());
}

#[test]
fn only_simple_plan_and_apply_commands_are_recognised() {
    assert_eq!(plan::subcommand("terraform plan"), Some(("", "plan")));
    assert_eq!(
        plan::subcommand("terraform -chdir=infra apply -auto-approve"),
        Some(("-chdir=infra", "apply"))
    );
    assert_eq!(plan::subcommand("terraform plan | tee x"), None);
    assert_eq!(plan::subcommand("echo terraform plan"), None);
}

#[test]
fn apply_without_target_waits_for_confirmation() {
    let mut s = State::live();
    s.input.insert("terraform apply");
    s.submit();
    assert!(s.confirm.is_some());
    assert!(s.blocks.is_empty());
    s.cancel();
    assert!(s.confirm.is_none());
}

#[test]
fn pull_requests_are_parsed_for_both_providers() {
    let gh = r#"[{"number":7,"title":"Arreglo","author":{"login":"ana"},"headRefName":"fix/x","reviewDecision":"REVIEW_REQUIRED","isDraft":false}]"#;
    let prs = review::parse(Provider::GitHub, gh).expect("gh");
    assert_eq!((prs[0].number, prs[0].author.as_str()), (7, "ana"));
    let gl = r#"[{"iid":3,"title":"MR","author":{"username":"luis"},"source_branch":"feature/y","draft":true}]"#;
    let mrs = review::parse(Provider::GitLab, gl).expect("glab");
    assert_eq!((mrs[0].number, mrs[0].draft), (3, true));
    assert!(review::parse(Provider::GitHub, "gh: not logged in").is_err());
}

#[test]
fn review_commands_quote_the_comment() {
    assert_eq!(
        review::command(Provider::GitHub, Action::Approve, 7, ""),
        Some("gh pr review 7 --approve".to_owned())
    );
    assert_eq!(
        review::command(Provider::GitHub, Action::RequestChanges, 7, "no '$(rm)'"),
        Some(r"gh pr review 7 --request-changes --body 'no '\''$(rm)'\'''".to_owned())
    );
    assert_eq!(
        review::command(Provider::GitHub, Action::RequestChanges, 7, "  "),
        None
    );
    assert_eq!(
        review::command(Provider::GitLab, Action::Approve, 3, ""),
        Some("glab mr approve 3".to_owned())
    );
}

#[test]
fn approving_needs_a_second_step() {
    let mut s = State::live();
    s.ask(Action::Approve, 7);
    assert!(s.confirm.is_some());
    assert!(!s.is_running(), "nada se envía sin confirmar");
}

#[test]
fn own_pull_requests_only_offer_comments() {
    let json = r#"[{"number":1,"title":"mío","author":{"login":"Ana"}},
                   {"number":2,"title":"del bot","author":{"login":"app/github-actions"}}]"#;
    let mut s = State::live();
    s.reviews = review::parse(Provider::GitHub, json).expect("gh");
    review::mark_own(&mut s.reviews, "ana\n");
    s.panel = terminal::tools::Panel::Git;
    let env = rune::Env {
        system_dark: true,
        scale: 2.0,
    };
    let mut rt = rune::Runtime::new(s, terminal::view, (1120.0, 700.0), env);
    rt.frame(0.0);
    assert!(rt.find("approve-1").is_none() && rt.find("changes-1").is_none());
    assert!(rt.find("comment-1").is_some() && rt.find("diff-1").is_some());
    assert!(rt.find("approve-2").is_some() && rt.find("changes-2").is_some());
}

#[test]
fn merge_is_offered_only_when_approved_and_green() {
    let ok = r#""statusCheckRollup":[{"conclusion":"SUCCESS"}]"#;
    let approved = r#""latestReviews":[{"state":"APPROVED"}]"#;
    let json = format!(
        r#"[
        {{"number":1,"headRefOid":"abc123",{ok},{approved}}},
        {{"number":2,"headRefOid":"b",{ok},"reviewDecision":"APPROVED"}},
        {{"number":3,"headRefOid":"c",{ok},"latestReviews":[]}},
        {{"number":4,"headRefOid":"d",{approved},"statusCheckRollup":[{{"conclusion":"FAILURE"}}]}},
        {{"number":5,"headRefOid":"e",{ok},"latestReviews":[{{"state":"APPROVED"}},{{"state":"CHANGES_REQUESTED"}}]}},
        {{"number":6,"headRefOid":"f",{ok},{approved},"isDraft":true}},
        {{"number":7,"headRefOid":"g",{ok},{approved},"reviewDecision":"REVIEW_REQUIRED"}}
    ]"#
    );
    let prs = review::parse(Provider::GitHub, &json).expect("gh");
    let mergeable: Vec<u64> = prs
        .iter()
        .filter(|r| r.mergeable)
        .map(|r| r.number)
        .collect();
    assert_eq!(mergeable, [1, 2]);

    assert_eq!(
        review::command(Provider::GitHub, Action::Merge, 1, "abc123"),
        Some("gh pr merge 1 --merge --match-head-commit 'abc123'".to_owned())
    );
    assert_eq!(
        review::command(Provider::GitHub, Action::Merge, 1, ""),
        None
    );
    assert_eq!(
        review::command(Provider::GitLab, Action::Merge, 1, "abc"),
        None
    );

    let mut s = State::live();
    s.reviews = prs;
    // Pedir la fusión de un PR no aprobado no abre confirmación.
    s.ask(Action::Merge, 3);
    assert!(s.confirm.is_none());
    s.ask(Action::Merge, 1);
    assert!(s.confirm.is_some() && !s.is_running());
    s.cancel();
    s.panel = terminal::tools::Panel::Git;
    let env = rune::Env {
        system_dark: true,
        scale: 2.0,
    };
    let mut rt = rune::Runtime::new(s, terminal::view, (1120.0, 2000.0), env);
    rt.frame(0.0);
    assert!(rt.find("merge-1").is_some() && rt.find("merge-3").is_none());
}
