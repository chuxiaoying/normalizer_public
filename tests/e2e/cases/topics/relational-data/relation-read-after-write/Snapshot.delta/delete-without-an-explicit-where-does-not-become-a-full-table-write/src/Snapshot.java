class DbFailure extends RuntimeException {}

class Snapshot {
    static int delta(int first, int second) throws DbFailure {
        int written;
        /* @normalizer-ir written = delete from bill as b returning affected_rows atomic throws DbFailure */
        return written;
    }
}
