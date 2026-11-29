class CleanupFailure extends RuntimeException {}

class CleanupService {
    static int removeClosed(boolean includeArchived) throws CleanupFailure {
        int removed;
        /* @normalizer-ir removed = delete from delivery as d
           where d.archived == includeArchived
           returning affected_rows atomic throws CleanupFailure */
        return removed;
    }
}
