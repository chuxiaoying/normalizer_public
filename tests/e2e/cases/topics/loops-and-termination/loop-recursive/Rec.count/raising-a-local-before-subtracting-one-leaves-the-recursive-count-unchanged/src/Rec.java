class Rec {
    static int count(int remaining) {
        if (remaining <= 0) return 0;
        int next = remaining + 1;
        return count(next - 1) + 1;
    }
}
