class SmallLoop {
    static long total(long value) {
        long answer = value;
        for (int i = 2; 9 > i; i = i + 2) answer += i;
        return answer;
    }
}
