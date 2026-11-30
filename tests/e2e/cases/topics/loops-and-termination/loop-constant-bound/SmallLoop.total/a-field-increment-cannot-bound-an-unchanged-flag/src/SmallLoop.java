class Counter { int position; }

class SmallLoop {
    static int total(boolean keepGoing) {
        Counter counter = new Counter();
        int sum = 0;
        for (counter.position = 0; keepGoing; counter.position++) {
            sum += counter.position;
        }
        return sum;
    }
}
