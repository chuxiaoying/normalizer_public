class CanonicalChecks {
    static int priority(boolean a, boolean b) {
        if (b) {
            if (a) return 10;
            return 20;
        }
        if (a) return 30;
        return 40;
    }
}
