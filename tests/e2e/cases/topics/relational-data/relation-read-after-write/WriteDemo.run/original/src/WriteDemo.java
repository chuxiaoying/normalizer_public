class DbError extends RuntimeException {}

class WriteDemo {
    static int run(int accountId) {
        int affected;
        /* @normalizer-ir
           affected = delete from bill as b
               where b.account_id == accountId
               returning affected_rows
               atomic throws DbError
        */
        return affected;
    }
}
