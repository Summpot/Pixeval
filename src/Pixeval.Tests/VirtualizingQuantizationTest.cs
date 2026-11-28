using Microsoft.VisualStudio.TestTools.UnitTesting;
using Pixeval.Controls;

namespace Pixeval.Tests;

[TestClass]
public sealed class VirtualizingQuantizationTest
{
    [TestMethod]
    [DataRow(400.25, 1.0, 400.0)]
    [DataRow(400.75, 1.0, 401.0)]
    [DataRow(400.25, 2.0, 400.0)]
    [DataRow(400.75, 2.0, 401.0)]
    [DataRow(400.5, 2.0, 400.5)]
    public void QuantizesSubpixelViewportToDevicePixels(double width, double scale, double expected) =>
        Assert.AreEqual(expected, LayoutQuantizationHelper.QuantizeToDevicePixels(width, scale));
}
