class Pair {
    long left;
    int right;

    Pair(long left) { this.left = left; }
    Pair(int left, int right) {
        this(-(long) left);
        this.right = right;
    }
}

class PairFactory {
    static Pair make(int value) {
        return new Pair(value, value + 1);
    }
}
