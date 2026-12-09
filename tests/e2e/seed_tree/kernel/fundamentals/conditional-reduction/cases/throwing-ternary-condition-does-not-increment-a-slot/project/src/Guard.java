import normalizer.intrinsics.N;

class Guard {
    @N.EntryState static int counter;
    static boolean unavailableDecision() {
        throw new IllegalArgumentException();
    }

    static int allowed(int value) {
        return unavailableDecision() ? ++counter : value;
    }
}
