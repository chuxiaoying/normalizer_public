class Guard {
    static boolean unavailableDecision() {
        throw new IllegalArgumentException();
    }

    static native int unavailable();

    static int allowed() {
        return unavailableDecision() ? unavailable() : 0;
    }
}
