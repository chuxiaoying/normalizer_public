class Counter { int position; }
class SmallLoop {
    static long total(long value) {
        Counter counter = new Counter();
        Counter alias = counter; Counter test = counter;
        long answer = value;
        for (counter.position = 2; test.position < 9; alias.position = 2 + alias.position) answer += counter.position;
        return answer;
    }
}
