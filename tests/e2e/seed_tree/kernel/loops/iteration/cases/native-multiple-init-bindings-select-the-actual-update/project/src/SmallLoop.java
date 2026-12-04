class SmallLoop {
    static long total(long value) {
        long answer = value;
        for (int base = 2, i = 1; i < 8; i += 3) answer += i + base;
        return answer;
    }
}
