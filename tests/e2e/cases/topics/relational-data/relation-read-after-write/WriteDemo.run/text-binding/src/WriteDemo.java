class DbError extends RuntimeException {}

class WriteDemo {
    static String run(int accountId) {
        String affected = "";
        /* @normalizer-ir
           affected = delete from bill as b
               where b.account_id == accountId
               returning affected_rows
               atomic throws DbError
        */
        return affected;
    }
}
