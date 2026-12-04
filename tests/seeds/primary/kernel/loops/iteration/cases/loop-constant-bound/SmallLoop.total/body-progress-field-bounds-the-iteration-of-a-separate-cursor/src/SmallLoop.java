class Counter {
    int next;
    int completed;
}
class SmallLoop {
    static int total(boolean resumed) {
        Counter counter = new Counter();
        counter.completed = resumed ? 1 : 0;
        int total = 0;
        for (counter.next = 1; counter.completed < 3; counter.next++) {
            total += counter.next;
            counter.completed += 1;
        }
        return total;
    }
}
