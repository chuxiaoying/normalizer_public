class Counter { int position; }

class SmallLoop {
    static int total() {
        Counter counter = new Counter();
        int sum = 0;
        for (int start = 0, end = 2; start < end; counter.position++) {
            sum += start;
        }
        return sum;
    }
}
