class SmallLoop {
    static long total(long value) {
        long answer = value;
        for (var i = 1; i < 8; i += 3) answer += i;
        return answer;
    }
}
