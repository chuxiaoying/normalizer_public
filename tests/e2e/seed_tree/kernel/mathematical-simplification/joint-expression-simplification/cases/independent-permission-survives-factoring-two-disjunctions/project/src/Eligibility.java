class Eligibility {
    static boolean eligible(boolean permitted, boolean direct, boolean ready, boolean fallback) {
        return permitted && (direct || ready) && (direct || !ready || fallback);
    }
}
