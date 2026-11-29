record Pair(int left, int right) {}
class PairFactory {
    static Pair make(boolean preferred) {
        Pair selected = preferred ? new Pair(8, 3) : null;
        if (selected != null) return selected;
        return new Pair(2, 4);
    }
}
