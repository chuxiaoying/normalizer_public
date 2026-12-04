class Counter {
    int position;
    final int weight = 4;
}
class SmallLoop {
    static int total(boolean highSeed) {
        Counter counter = new Counter();
        int sum = highSeed ? 10 : 1;
        for (counter.position = 0; counter.position < 3; counter.position++) {
            sum += counter.weight + counter.position;
        }
        return sum;
    }
}
