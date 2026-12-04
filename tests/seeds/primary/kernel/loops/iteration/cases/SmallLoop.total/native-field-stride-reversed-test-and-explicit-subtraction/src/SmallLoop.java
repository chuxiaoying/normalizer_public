class Counter { int position; }
class SmallLoop {
    static long total(long value) {
        Counter counter = new Counter();
        Counter alias = counter; Counter test = counter;
        long answer = value;
        for (counter.position = 9; 2 <= test.position; alias.position = alias.position - 2) answer += counter.position;
        return answer;
    }
}
