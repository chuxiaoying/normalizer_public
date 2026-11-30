class SmallLoop {
    static int total() {
        int[] weights = new int[] {4, 7, 10};
        int packaging = 3;
        int total = 0;
        for (int weight : weights) {
            total += 2 + packaging;
        }
        return total;
    }
}
