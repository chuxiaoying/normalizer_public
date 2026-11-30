class DbFailure extends RuntimeException {}

class Snapshot {
    static int delta(int first, int second) throws DbFailure {
        int written;
        /* @normalizer-ir written = insert into bill values { account_id: first, account_id: second } returning affected_rows atomic throws DbFailure */
        return written;
    }
}
