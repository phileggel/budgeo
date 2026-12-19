use super::*;

#[test]
fn test_imv420_the_last_group_but_to_sort_is_proposed_or_to_sort_when_it_is_the_only_one() {
    let proposed = |groups: &[&str]| {
        let groups: Vec<String> = groups.iter().map(|&group| group.to_owned()).collect();
        proposed_group(&groups, Language::Fr)
    };
    assert_eq!(proposed(&["Courant", "Épargne", "A classer"]), "Épargne");
    assert_eq!(proposed(&["À classer", "Épargne"]), "Épargne");
    assert_eq!(proposed(&["À classer"]), "À classer");
}
