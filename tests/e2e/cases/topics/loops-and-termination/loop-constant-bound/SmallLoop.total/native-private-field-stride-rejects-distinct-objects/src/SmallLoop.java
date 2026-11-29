class Counter { int position; }
class SmallLoop {
    static long total(long value) {
        Counter counter = new Counter();
        Counter alias = new Counter(); Counter test = counter;
        long answer = value;
        for (counter.position = 1; test.position < 8; alias.position += 3) answer += counter.position;
        return answer;
    }
}
