class Guard {
    static boolean unavailableDecision() {
        throw new IllegalArgumentException();
    }

    static int allowed(int value) {
        return unavailableDecision() ? ++value : 0;
    }
}
