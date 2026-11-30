class ProfiledDecision {
    static int classify(boolean available, boolean fallback) {
        int value = 0;
        if (available || fallback) {
            value = 1;
        }
        return value;
    }
}
