record Pair(int left, int right) {}

class PairFactory {
    static Pair make(int value) {
        return new Pair(value + 1, value);
    }
}
