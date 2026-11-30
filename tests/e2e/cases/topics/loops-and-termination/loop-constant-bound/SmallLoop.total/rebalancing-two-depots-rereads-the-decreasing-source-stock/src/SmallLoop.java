class SmallLoop {
    static int total() {
        int sourceStock = 6;
        for (int destinationStock = 0; destinationStock < sourceStock; destinationStock++) {
            sourceStock -= 1;
        }
        return sourceStock;
    }
}
