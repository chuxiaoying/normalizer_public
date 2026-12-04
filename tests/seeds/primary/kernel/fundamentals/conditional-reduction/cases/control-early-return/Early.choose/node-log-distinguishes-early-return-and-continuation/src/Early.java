class Early {
    static int choose(boolean useFallback, int value, int fallback) {
        if (useFallback) {
            int chosen = fallback;
            return chosen;
        }
        return value;
    }
}
