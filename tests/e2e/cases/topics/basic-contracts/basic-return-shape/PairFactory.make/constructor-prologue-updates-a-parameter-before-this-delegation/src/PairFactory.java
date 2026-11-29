class Pair {
    int left;
    int right;

    Pair(int left) { this.left = left; }
    Pair(int left, int right) {
        left = right + 2;
        this(left);
        this.right = right;
    }
}

class PairFactory {
    static Pair make(int value) {
        return new Pair(value, value + 1);
    }
}
