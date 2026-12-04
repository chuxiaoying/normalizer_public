class DatabaseWriteError extends RuntimeException {}

class CleanupService {
    static double removeClosed(int accountId, boolean enabled, int a, int b, int shift, double adjustment, double surcharge) {
        int affected;
        /* @normalizer-ir
           affected = delete from bill as b
               where b.archived == enabled and b.account_id == accountId
               returning affected_rows
               atomic throws DatabaseWriteError
        */
        int selected = enabled ? a : b;
        double charge = affected > 0 ? surcharge : 0.5;
        return (charge + adjustment) * ((selected + shift) * (selected - shift));
    }
}
