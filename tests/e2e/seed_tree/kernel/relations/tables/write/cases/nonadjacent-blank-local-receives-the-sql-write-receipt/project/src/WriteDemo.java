class DbError extends RuntimeException {}

class WriteDemo {
    static int run(int accountId) {
        int affected;
        int selectedAccount = accountId;
        /* @normalizer-ir
           affected = delete from bill as b
               where b.account_id == selectedAccount
               returning affected_rows
               atomic throws DbError
        */
        return affected;
    }
}
