class SmallLoop {
    static long total(long value) {
        long answer = value;
        for (int i = 1, base = i; i < 8; i += 3) answer += i + base;
        return answer;
    }
}
