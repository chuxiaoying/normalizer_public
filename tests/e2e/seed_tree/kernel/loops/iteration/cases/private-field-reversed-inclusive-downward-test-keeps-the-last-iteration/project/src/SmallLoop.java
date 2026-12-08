class Counter { int position; }
class SmallLoop {
    static int total() {
        Counter counter = new Counter(); Counter alias = counter; int sum = 0;
        for (counter.position = 2; 0 <= counter.position; alias.position--) sum += counter.position + 1;
        return sum;
    }
}
