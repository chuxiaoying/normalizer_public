class NestedLoop {
    static int count(int base) {
        int total = 0;
        for (int day = 0; day < 31; day++) {
            for (int location = 0; location < 64; location++) {
                for (int product = 0; product < 16; product++) {
                    total += base + day * (location + 1) + product;
                }
            }
        }
        return total;
    }
}
