package main
import (
    tick "time"
    math "demo.local/orders/lib"
)
type Queue struct{}
func (q Queue) Run(x int) int { return math.Score(x) }
func Stamp() tick.Time { return tick.Now() }
func Dynamic(tick func() int) int { return tick() }
func main(){ go Stamp() }
