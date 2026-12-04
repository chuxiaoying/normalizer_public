class Account { int id; }
class Bill { int account_id; }
class MixedTemporal {
    static int settle(int[] options, boolean enabled) {
        int backup = 3;
        if (enabled) {
            Account[] accounts;
            /* @normalizer-ir accounts = from account as a yield { id: a.id } */
            Bill[] bills;
            /* @normalizer-ir bills = from bill as b yield { account_id: b.account_id } */
            int computed;
            /* @normalizer-ir computed = count from accounts as a join bills as b on a.id == b.account_id */
            backup = computed;
        }
        int selected;
        /* @normalizer-ir selected = choose from options else backup */
        return selected;
    }
}
