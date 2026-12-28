from time import time as now
from logic import score as rank

def run(x):
    return rank(x)
def audit():
    return now()
def callback(now):
    return now()
def open():
    return 1
def local():
    return open()
class Queue:
    def submit(self, item):
        return item
def test_run():
    assert run(0) == 0

if __name__ != "__main__":
    raise RuntimeError("do not import")
