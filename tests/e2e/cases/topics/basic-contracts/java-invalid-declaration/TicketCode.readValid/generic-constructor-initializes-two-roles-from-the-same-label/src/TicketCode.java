final class Captions<T> {
    final T primary;
    final T audit;
    final T fallback;

    Captions(T label, T fallback) {
        this.primary = label;
        this.audit = label;
        this.fallback = fallback;
    }
}

class TicketCode {
    static String readValid(boolean withAudit, String label, String backup) {
        Captions<String> captions = new Captions<String>(label, backup);
        return withAudit ? captions.primary + "/" + captions.audit : captions.fallback;
    }
}
